//! The package checker: lowers every declaration of a resolved package to IR
//! v2 and runs the typl composite and scalar checks plus the ridl interaction
//! checks (typl language reference
//! §4–§12, §16; ridl language reference §3–§14, §16).
//!
//! Diagnostics accumulate; lowering continues past errors — the checker never
//! returns a hard error (ADR-0004 §5). Every check lowers as far as honesty
//! allows: an erroneous declaration still appears in the IR when its shape is
//! representable, with the diagnostic marking the failure. Duplicate
//! declarations lower once — exactly the resolver's first-wins winner
//! (ADR-0007 decision 6).
//!
//! Division of labour with the neighbouring passes:
//!
//! - the resolver ([`resolve_package`]) owns the module diagnostics
//!   (TYPL-00x); its diagnostics are **not** repeated here — a renderer merges
//!   [`Resolution::diagnostics`] and [`CheckedPackage::diagnostics`] itself
//!   (both use the same package-relative [`FileId`] scheme; see
//!   [`ridl_core::diag::remap_diagnostics`]);
//! - doc-comment semantics (`Decl::doc`, `labels`, `deprecated`) land with the
//!   task 14 doc scanner — this pass leaves them empty;
//! - every lowered `TypeDef` and `Field` carries a populated `InitValue`
//!   (typl §5.8): the **declared** `= value` init (validated as TYPL-109)
//!   when present, otherwise the value derived from the §5.8 table by
//!   [`crate::init`]. A named type whose init is neither declared nor derivable
//!   is marked `{ derivable: false }` and reported as TYPL-115 (info).

use std::collections::hash_map::Entry;
use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};
use std::path::Path;
use std::sync::{LazyLock, Mutex, PoisonError};

use ridl_core::db::{InputFile, profile_of_path};
use ridl_core::diag::{DiagCode, Diagnostic, FileId, FixIt, Label, Severity, SourceMap, Span};
use ridl_core::interface_lock::{self, InterfaceLock, LockEntry, LockKey};
use ridl_core::limits::{BYTES_BOUND_MAX, PAYLOAD_CEILING, STRING_BOUND_MAX_CHARS};
use ridl_core::package::{Package, Workspace, package_of};
use ridl_ir::name::{camel_case, pascal_case, snake_case};
use ridl_ir::v2;
use ridl_syntax::ast::{self, AstNode, Definition, HasDocComments, HasModifiers, HasName};
use ridl_syntax::{Profile, SyntaxKind};
use rowan::TextRange;

use crate::doc_lint;
use crate::docs;
use crate::expr::{self, ContractScope, ExprType};
use crate::init;
use crate::lint;
use crate::old_match;
use crate::resolve::{
    Resolution, Symbol, SymbolKind, declared_name, declared_symbols, hidden_package_reason,
    name_range, package_named, qualified_segments, resolve_doc_info, resolve_package,
    significant_text, source_file,
};
use crate::scalar::{
    DiagKind, ExactValue, FloatRange, IntRange, derive_float_width, derive_int_width,
    enumset_width, validate_range, validate_step,
};
use crate::timing;
use crate::ucum::parse_ucum;

mod nested;

/// A checked package: its lowered IR and the checker's own diagnostics.
///
/// The diagnostics' spans carry a [`FileId`] indexing `pkg.files(db)` in order
/// — the same package-relative scheme [`Resolution`] uses. The resolver's
/// diagnostics are not repeated here; a renderer reads both and remaps them
/// onto its own source map with [`ridl_core::diag::remap_diagnostics`].
#[derive(Debug, Clone, PartialEq)]
pub struct CheckedPackage {
    pub ir: v2::Package,
    pub diagnostics: Vec<Diagnostic>,
    /// The nested members the package declares: the lock key text of the
    /// member (the key of its one instance, or the key of an instance without
    /// the trailing index) and the span of the member name. [`check_package`]
    /// reports RIDL-418 at the site of a member whose instance key collides.
    pub nested_sites: Vec<(String, Span)>,
    /// The constants a contract clause reads as float-backed, under the name
    /// the package binds. The IR does not say this for a `const = const` chain
    /// or for a value written `10.0`. Empty when no command or query has an
    /// attribute block.
    pub float_constants: BTreeSet<String>,
    /// The constants typed as durations in the package's contract vocabulary,
    /// under the names the package binds, including untyped constant chains.
    /// Empty when no command or query has an attribute block.
    pub duration_constants: BTreeSet<String>,
    /// The enum constants in the package's contract vocabulary, from the names
    /// the package binds to canonical enum references. Empty when no command
    /// or query has an attribute block.
    pub enum_constants: BTreeMap<String, String>,
}

/// Checks `pkg` and lowers it to IR v2 (typl reference §4–§12, §16.2–§16.3)
/// without the interface identity fold: every interface shape carries
/// `number: 0, provisional: true`, `retired` is empty, and no RIDL-409 is
/// reported. [`check_package`] adds the unit's numbering on top.
///
/// The split keeps the per-package work in one memoized query while the
/// numbering, which reads every package of the unit, runs once per unit in
/// [`unit_numbering`]: this query never calls [`check_package`], so the two
/// cannot form a cycle.
///
/// `std` is the embedded `ridl.std` package, threaded in exactly as
/// [`resolve_package`] takes it (its constructor needs `&mut RidlDatabase`,
/// which a tracked query cannot hold).
#[salsa::tracked(returns(clone))]
pub(crate) fn lower_package(
    db: &dyn salsa::Database,
    ws: Workspace,
    pkg: Package,
    std: Package,
) -> CheckedPackage {
    let resolution = resolve_package(db, ws, pkg, std);
    let package_name = pkg.name(db).clone();
    let files = pkg.files(db).clone();

    // Checker diagnostics point into the package's own files; their FileId
    // indexes pkg.files(db) in order (the Resolution scheme).
    let mut sources = SourceMap::new();
    let file_ids: Vec<FileId> = files
        .iter()
        .map(|file| sources.file_id(file.path(db), file.text(db)))
        .collect();

    // Resolve the package timing defaults once: `[defaults].timing` for
    // signals and events (ridl §9.1), and `[defaults].command_timing` and
    // `[defaults].query_timing` for commands and queries (ridl §9.3). Each
    // winning raw string (package `[defaults]` already shadows the workspace
    // default per key, merged at load) is parsed here — `ridl-core` cannot
    // depend on `ridl-sem`, so a malformed string is MANI-009, spanning the
    // package's first file, and that key falls back to its own built-in.
    let mut default_diagnostics = Vec::new();
    // The span is the package's first file. A package with no interned files
    // cannot carry one, so the diagnostic falls back to the detached id
    // (rendered as a bare coded message) rather than vanishing — a dropped
    // manifest error is worse than an unanchored one.
    let manifest_file = file_ids.first().copied().unwrap_or(FileId::DETACHED);
    let defaults = pkg.defaults(db);
    let mut resolve_default = |key: &str,
                               raw: Option<&String>,
                               parse: fn(&str) -> Result<timing::TimingSpec, String>,
                               builtin: fn() -> timing::TimingSpec| {
        let Some(raw) = raw else {
            return builtin();
        };
        parse(raw).unwrap_or_else(|reason| {
            default_diagnostics.push(Diagnostic {
                code: DiagCode::MANI_009,
                severity: Severity::Error,
                message: format!("invalid `[defaults].{key}` in the package manifest: {reason}"),
                primary: Span {
                    file: manifest_file,
                    range: TextRange::empty(0.into()),
                },
                labels: Vec::new(),
                fixits: Vec::new(),
            });
            builtin()
        })
    };
    let default_timing = resolve_default(
        "timing",
        defaults.timing.as_ref(),
        timing::parse_default_timing,
        timing::builtin_default_timing,
    );
    let default_command_timing = resolve_default(
        "command_timing",
        defaults.command_timing.as_ref(),
        timing::parse_rpc_default_timing,
        timing::builtin_command_timing,
    );
    let default_query_timing = resolve_default(
        "query_timing",
        defaults.query_timing.as_ref(),
        timing::parse_rpc_default_timing,
        timing::builtin_query_timing,
    );

    let mut checker = Checker {
        db,
        ws,
        std,
        pkg,
        package_name: package_name.clone(),
        resolution,
        file_ids,
        current_file: 0,
        diagnostics: default_diagnostics,
        default_timing,
        default_command_timing,
        default_query_timing,
        interface_signals: Vec::new(),
        interface_name: String::new(),
        interface_internal: false,
        shape_lock_prefix: String::new(),
        nested_sites: Vec::new(),
        contract_vocabulary: None,
    };

    let mut decls = Vec::new();
    let mut interfaces = Vec::new();
    let mut services = Vec::new();
    // The name each old-form service declaration is told to take (RIDL-142),
    // computed over the whole package before any file is lowered.
    let old_service_suggestions = checker.suggest_old_service_names(&files);
    let mut composite_starts = Vec::new();
    // Every winning declaration's name and site, and the names of the open
    // enums among them, for the RIDL-149 check over the type namespace below.
    let mut declaration_sites = Vec::new();
    let mut open_enums: HashSet<String> = HashSet::new();
    for (index, file) in files.iter().enumerate() {
        checker.current_file = index;
        let source = source_file(db, *file);
        for definition in source.definitions() {
            // First-wins: lower exactly the resolver's winner (ADR-0007
            // decision 6); a losing duplicate was already reported (TYPL-009).
            if !checker.is_winner(*file, &definition) {
                continue;
            }
            if let Some(name) = declared_name(&definition) {
                if matches!(&definition, Definition::Struct(_) | Definition::Union(_)) {
                    composite_starts.push((name.clone(), index, name_range(&definition)));
                }
                if matches!(&definition, Definition::Enum(decl) if decl.is_open()) {
                    open_enums.insert(name.clone());
                }
                declaration_sites.push((name, index, name_range(&definition)));
            }
            if let Some(decl) = checker.lower_definition(&definition) {
                decls.push(decl);
            }
        }
        // The ridl interaction layer (structural checks,
        // lowering): interfaces land in `Package.interfaces` in source order.
        for interface in source.interfaces() {
            if !checker.is_winner(*file, &interface) {
                continue;
            }
            interfaces.push(checker.lower_interface(&interface));
        }
        // Services: the global published declarations. A service is a symbol
        // of its package (ADR-0034), so the resolver's first-wins rule applies
        // to it as to an interface; a loser was reported as TYPL-009. A service
        // that is not declared with one CamelCase name binds nothing and is
        // reported as RIDL-142.
        for service in source.services() {
            // A service the parser recovered without a name does not lower,
            // for the reason a nameless interaction does not: a service is
            // published at its global name, and the empty address is not one.
            // The parser has already reported FORM-101, so no second
            // diagnostic is raised here.
            let Some(dotted) = service.name() else {
                continue;
            };
            if service.declared_name().is_none() {
                if let Some(suggested) =
                    old_service_suggestions.get(&(index, dotted.syntax().text_range().start()))
                {
                    checker.report_old_service_name(&service, suggested);
                }
                continue;
            }
            if !checker.is_winning_service(*file, &service) {
                continue;
            }
            services.push(checker.lower_service(&service));
        }
        // Visibility exposure (TYPL-005, RIDL-143) is a whole-file pass over
        // the top-level items rather than a step of each lowering, so no
        // declaration kind can escape it (issue #161).
        checker.check_exposure(&source);
        // Stream-position narrowing runs on ridl-profile files only: in a
        // `.typl` parse the parser itself reports every stream as TYPL-301.
        if profile_of_path(file.path(db)) == Profile::Ridl {
            checker.check_stream_positions(&source);
        }
    }

    checker.check_recursion(&composite_starts);
    checker.check_unknown_type_names(&declaration_sites, &open_enums);

    // The ridl lint pass: four advisory codes over the interaction
    // declarations, emitted as ordinary diagnostics once lowering has settled.
    lint::lint_package(&mut checker, &files);
    // The doc lints (ADR-0026) over the package's `.typl` and `.ridl` files.
    doc_lint::lint_package(&mut checker, &files);
    old_match::lint_package(&mut checker, &files);

    let float_constants = checker
        .contract_vocabulary
        .iter()
        .flat_map(|vocabulary| &vocabulary.consts)
        .filter(|(_, found)| matches!(found, ExprType::Numeric(_, expr::NumericBacking::Float)))
        .map(|(name, _)| name.clone())
        .collect();
    let duration_constants = checker
        .contract_vocabulary
        .iter()
        .flat_map(|vocabulary| &vocabulary.consts)
        .filter(|(_, found)| matches!(found, ExprType::Duration))
        .map(|(name, _)| name.clone())
        .collect();

    let enum_constants = checker
        .contract_vocabulary
        .iter()
        .flat_map(|vocabulary| &vocabulary.consts)
        .filter_map(|(name, found)| match found {
            ExprType::EnumType(reference) => Some((name.clone(), reference.clone())),
            _ => None,
        })
        .collect();

    CheckedPackage {
        ir: v2::Package {
            name: package_name,
            decls,
            interfaces,
            services,
            retired: Vec::new(),
            unit: pkg.unit(db).clone(),
        },
        diagnostics: checker.diagnostics,
        nested_sites: checker.nested_sites,
        float_constants,
        duration_constants,
        enum_constants,
    }
}

/// Checks `pkg` and lowers it to IR v2 (typl reference §4–§12, §16.2–§16.3),
/// every interface shape numbered in its unit's one numbering space.
///
/// The lowering is [`lower_package`]. The interface identity fold (lock
/// design §3, §4, §8) runs once per unit in [`unit_numbering`]; this query
/// folds the unit's result into the package: each shape takes the number of
/// its lock key (the catalog name, [`v2::relative_name`], for a declared
/// interface; the service's global name for an inline shape),
/// `Package.retired` takes the retired entries this package owns, each
/// spelled as its lock key, and the unit's anchor package reports one
/// RIDL-409 per live entry with no declaration, on the entry's line of the
/// unit's lock. A retired interface entry is owned by the package its key
/// names (the unit's root for a key with no dot), when that package is a
/// package of the unit. Otherwise a retired instance key of a nested member
/// (`cluster.Screen.slots.4`, or `cluster.Screen.slot0`) is owned by the
/// package its outer interface's key names (`cluster.Screen` names the package
/// `cluster`), when the lock holds the outer key, live or retired, and that
/// package is a package of the unit. Every other entry goes on the unit's
/// anchor: an entry whose owner is not a package of the unit (a deleted
/// package, or the root when no file of the unit declares the root package),
/// and every `service:` entry, instance keys included.
///
/// A package outside `ws` — the embedded `ridl.std` checked on its own, or
/// the language server's overlay for a file outside the workspace — is a
/// unit of its own and is numbered alone, as a single-file package is.
///
/// `std` is the embedded `ridl.std` package, threaded in exactly as
/// [`resolve_package`] takes it.
#[salsa::tracked(returns(clone))]
pub fn check_package(
    db: &dyn salsa::Database,
    ws: Workspace,
    pkg: Package,
    std: Package,
) -> CheckedPackage {
    let mut checked = lower_package(db, ws, pkg, std);
    let unit = pkg.unit(db);
    let package_name = pkg.name(db);
    let lock = pkg.lock(db).as_ref();
    let alone;
    let (numbering, unit_packages) = if ws.packages(db).contains(&pkg) {
        let members = ws
            .packages(db)
            .iter()
            .filter(|member| member.unit(db) == unit)
            .map(|member| member.name(db).clone())
            .collect();
        (unit_numbering(db, ws, unit.clone(), std), members)
    } else {
        alone = number_unit(unit, lock.map(|lock| &lock.lock), &[&checked.ir]);
        (&alone, vec![package_name.clone()])
    };

    let number = |interface: &mut v2::Interface, key: &LockKey| {
        let (number, provisional) = numbering.numbers[key];
        interface.number = number;
        interface.provisional = provisional;
    };
    for interface in &mut checked.ir.interfaces {
        let name = v2::relative_name(unit, package_name, &interface.name);
        number_instances(interface, &name, false, numbering);
        number(interface, &LockKey::Interface(name));
    }
    for service in &mut checked.ir.services {
        let key = LockKey::Service(service.name.clone());
        for slot in &mut service.shapes {
            if let Some(v2::service_shape::Kind::Inline(inline)) = slot.kind.as_mut() {
                number_instances(inline, &service.name, true, numbering);
                number(inline, &key);
            }
        }
    }

    // A nested member whose instance key equals another key of the unit is
    // RIDL-418, reported at the member's name by the package that declares it.
    // Only the key of a named member can collide: an indexed key ends with a
    // decimal segment, which no shape key has, and only another member of the
    // same name in the same body spells it, which RIDL-402 refuses before the
    // member is numbered.
    for (prefix, span) in &checked.nested_sites {
        let collision = numbering
            .collisions
            .iter()
            .find(|key| key.to_string() == *prefix);
        if let Some(key) = collision {
            checked.diagnostics.push(Diagnostic {
                code: DiagCode::RIDL_418,
                severity: Severity::Error,
                message: format!(
                    "the lock key `{key}` of an instance of this nested member equals another \
                     lock key of the unit, so the lock cannot tell the two apart — rename the \
                     member or the other declaration (ridl §11, §14.1)"
                ),
                primary: *span,
                labels: Vec::new(),
                fixits: Vec::new(),
            });
        }
    }

    // A retired interface entry goes on the package that owns its key. An
    // entry whose owner is not a package of the unit (a deleted package, or
    // the root when no file of the unit declares the root package), and every
    // `service:` entry, goes on the unit's anchor. Every entry is spelled as the
    // lock spells it, which is its catalog name, so the unit's list is the
    // concatenation of its packages' lists.
    let is_anchor = numbering.anchor == *package_name;
    for (key, number) in &numbering.retired {
        let carried = match key {
            LockKey::Interface(name) => {
                let owner = retired_owner(
                    unit,
                    name,
                    numbering
                        .nests
                        .then(|| lock.map(|lock| &lock.lock))
                        .flatten(),
                    &unit_packages,
                );
                match owner {
                    Some(owner) => owner == *package_name,
                    None => is_anchor,
                }
            }
            LockKey::Service(_) => is_anchor,
        };
        if carried {
            checked.ir.retired.push(v2::RetiredInterface {
                name: key.to_string(),
                number: *number,
            });
        }
    }

    if let Some(lock) = lock
        && is_anchor
    {
        // The unit's `interfaces.lock` is interned after the package's own
        // files, so a lock diagnostic carries the index `files.len()`. Every
        // renderer that remaps this pass's diagnostics pushes the lock's own
        // id last in the same way (plan decision PD-12). Only the position
        // matters here, so the texts are not copied.
        let mut sources = SourceMap::new();
        for file in pkg.files(db) {
            sources.file_id(file.path(db), "");
        }
        let lock_file = sources.file_id(&lock.path, "");
        let unit_dir = unit_dir(&lock.path);
        for entry in &numbering.orphans {
            checked.diagnostics.push(Diagnostic {
                code: DiagCode::RIDL_409,
                severity: Severity::Error,
                message: orphan_entry_message(&entry.key, &unit_dir, numbering.any_provisional),
                primary: Span {
                    file: lock_file,
                    range: entry.range,
                },
                labels: Vec::new(),
                fixits: Vec::new(),
            });
        }
    }
    checked
}

/// Gives each instance of each nested member of `interface` the number its
/// lock key has in `numbering`. `shape_key` is the key text of the shape: the
/// catalog name, or the service's global name when `inline` is true.
fn number_instances(
    interface: &mut v2::Interface,
    shape_key: &str,
    inline: bool,
    numbering: &UnitNumbering,
) {
    for decl in &mut interface.interactions {
        let Some(v2::decl::Kind::NestedMember(nested)) = decl.kind.as_mut() else {
            continue;
        };
        let indexed = nested.count.is_some();
        for (position, instance) in nested.instances.iter_mut().enumerate() {
            let name = if indexed {
                format!("{shape_key}.{}.{position}", decl.name)
            } else {
                format!("{shape_key}.{}", decl.name)
            };
            let key = if inline {
                LockKey::Service(name)
            } else {
                LockKey::Interface(name)
            };
            if let Some((number, provisional)) = numbering.numbers.get(&key) {
                instance.number = *number;
                instance.provisional = *provisional;
            }
        }
    }
}

/// The package that carries the retired interface entry `key`: the package
/// its key names, when that is one of `unit_packages`, whatever the key is.
/// Only when it is not, and only when `lock` is given, a key with the form of
/// a nested member's instance key belongs to the package its outer key names:
/// `<outer>.<member>` or `<outer>.<member>.<index>`, where `member` starts
/// with an ASCII lowercase letter (RIDL-163), the lock holds `outer`, and its
/// package is one of `unit_packages`. The caller gives `lock` only for a unit
/// that declares a nested member, so a unit without one places every retired
/// entry as it did before nested members existed. `None` means the unit's
/// anchor.
fn retired_owner(
    unit: &str,
    key: &str,
    lock: Option<&InterfaceLock>,
    unit_packages: &[String],
) -> Option<String> {
    let owner_of = |name: &str| match name.rsplit_once('.') {
        Some((dir, _)) => format!("{unit}.{dir}"),
        None => unit.to_string(),
    };
    let direct = owner_of(key);
    if unit_packages.contains(&direct) {
        return Some(direct);
    }
    // An instance key `<outer>.<member>[.<index>]`: strip a trailing index,
    // then the member name, and use the outer key when the lock holds it.
    let held = |name: &str| {
        lock.is_some_and(|lock| {
            lock.entries
                .iter()
                .any(|entry| entry.key == LockKey::Interface(name.to_string()))
        })
    };
    let without_index = match key.rsplit_once('.') {
        Some((head, last)) if ridl_core::interface_lock::is_index(last) => head,
        _ => key,
    };
    let (outer, member) = without_index.rsplit_once('.')?;
    if member.starts_with(|first: char| first.is_ascii_lowercase()) && held(outer) {
        let owner = owner_of(outer);
        if unit_packages.contains(&owner) {
            return Some(owner);
        }
    }
    None
}

/// The interface identity fold of one unit (lock design §3, §4, §8): what
/// [`unit_numbering`] found, which [`check_package`] folds into each package
/// of the unit.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct UnitNumbering {
    /// Every interface shape of the unit, by its lock key, with its number
    /// and whether the number is provisional.
    pub numbers: BTreeMap<LockKey, (u32, bool)>,
    /// The lock's retired entries in number order, the key spelled as the
    /// lock spells it (plan decision PD-2).
    pub retired: Vec<(LockKey, u32)>,
    /// The live entries with no declaration in the unit, in file order: one
    /// RIDL-409 each, reported by the anchor package.
    pub orphans: Vec<LockEntry>,
    /// Whether some shape got a provisional number — the condition that
    /// makes RIDL-409 name `--rename` beside `--retire`.
    pub any_provisional: bool,
    /// The anchor package of the unit: the source package named like the
    /// unit when it exists, else the first package of the unit in byte order
    /// of name. It reports the unit's RIDL-409 diagnostics and carries the
    /// retired entries that name no package of the unit.
    pub anchor: String,
    /// The instance keys of nested members that equal another key of the unit:
    /// a shape key or another instance key (RIDL-418). Each is numbered once,
    /// as the one key it is.
    pub collisions: Vec<LockKey>,
    /// Whether the lowered packages of the unit hold an instance key: an
    /// instance of a nested member that lowered. A nested member that fails
    /// to lower adds none. Only then does a retired entry go on the package
    /// of an outer key.
    pub nests: bool,
}

/// Numbers every interface shape of the unit `unit` once, over
/// [`lower_package`] of every package of `ws` that belongs to the unit.
///
/// The unit's lock is the one every package of the unit carries, read by the
/// loader from the manifest directory.
#[salsa::tracked(returns(ref))]
pub fn unit_numbering(
    db: &dyn salsa::Database,
    ws: Workspace,
    unit: String,
    std: Package,
) -> UnitNumbering {
    let packages: Vec<Package> = ws
        .packages(db)
        .iter()
        .copied()
        .filter(|pkg| *pkg.unit(db) == unit)
        .collect();
    let lock = packages
        .first()
        .and_then(|pkg| pkg.lock(db).as_ref())
        .map(|lock| &lock.lock);
    let lowered: Vec<CheckedPackage> = packages
        .iter()
        .map(|pkg| lower_package(db, ws, *pkg, std))
        .collect();
    let irs: Vec<&v2::Package> = lowered.iter().map(|checked| &checked.ir).collect();
    number_unit(&unit, lock, &irs)
}

/// Gives every interface shape of `packages`, the lowered packages of the
/// unit `unit`, its number (lock design §3).
///
/// A shape whose lock key — the catalog name for a declared interface, or
/// `service:` followed by the service's global name for an inline shape — has
/// a live entry in `lock` is frozen at the entry's number. Every other shape
/// is provisional: it takes the numbers from the lock's `next` upward (from 1
/// with no lock), in the order of the key's name (byte order, a digit-only
/// segment compared as a number), an interface before an inline shape spelled
/// the same. The instances of nested members are keyed and numbered the same
/// way, beside the shapes. The order is the keys', never the files' or
/// the packages', so a file rename or move changes no provisional number. A
/// retired entry does not freeze anything: its name is free, and a
/// declaration under it is a new interface (lock design §4).
fn number_unit(
    unit: &str,
    lock: Option<&InterfaceLock>,
    packages: &[&v2::Package],
) -> UnitNumbering {
    let anchor = packages
        .iter()
        .map(|package| package.name.as_str())
        .find(|name| *name == unit)
        .or_else(|| packages.iter().map(|package| package.name.as_str()).min())
        .unwrap_or(unit)
        .to_string();

    let mut keys: Vec<LockKey> = packages
        .iter()
        .flat_map(|package| {
            package.shapes().map(|shape| {
                if shape.is_inline() {
                    LockKey::Service(shape.name.to_string())
                } else {
                    LockKey::Interface(package.catalog_name(&shape))
                }
            })
        })
        .collect();
    // One key per instance of a nested member: the key of its outer shape, the
    // member name, and the index for the indexed form (ADR-0037).
    let instance_keys: Vec<LockKey> = packages
        .iter()
        .flat_map(|package| {
            package.instances().map(|slot| {
                let name = package.instance_name(&slot);
                if slot.shape.is_inline() {
                    LockKey::Service(name)
                } else {
                    LockKey::Interface(name)
                }
            })
        })
        .collect();
    // An instance key that another key of the unit also spells (a shape key or
    // another instance key) is numbered once and reported as RIDL-418.
    let mut collisions: Vec<LockKey> = Vec::new();
    for key in &instance_keys {
        let spelled = keys.iter().filter(|other| *other == key).count()
            + instance_keys.iter().filter(|other| *other == key).count();
        if spelled > 1 && !collisions.contains(key) {
            collisions.push(key.clone());
        }
    }
    let nests = !instance_keys.is_empty();
    keys.extend(instance_keys);
    // The order of the names, a digit-only segment compared as a number; the
    // interface first when an interface and an inline shape are spelled the
    // same.
    sort_provisional(&mut keys);

    let mut next = lock.map_or(1, |lock| lock.next);
    let mut any_provisional = false;
    let mut numbers = BTreeMap::new();
    for key in keys {
        if numbers.contains_key(&key) {
            // Two shapes with one key take the one number. A service's global
            // name is unique in a loaded workspace, so this is a guard only.
            continue;
        }
        let number = match lock.and_then(|lock| lock.live(&key)) {
            Some(entry) => (entry.number, false),
            None => {
                next += 1;
                any_provisional = true;
                (next - 1, true)
            }
        };
        numbers.insert(key, number);
    }

    let Some(lock) = lock else {
        return UnitNumbering {
            numbers,
            retired: Vec::new(),
            orphans: Vec::new(),
            any_provisional,
            anchor,
            collisions,
            nests,
        };
    };
    let mut retired: Vec<(LockKey, u32)> = lock
        .entries
        .iter()
        .filter(|entry| entry.retired)
        .map(|entry| (entry.key.clone(), entry.number))
        .collect();
    retired.sort_by_key(|(_, number)| *number);
    UnitNumbering {
        orphans: lock
            .entries
            .iter()
            .filter(|entry| !entry.retired && !numbers.contains_key(&entry.key))
            .cloned()
            .collect(),
        numbers,
        retired,
        any_provisional,
        anchor,
        collisions,
        nests,
    }
}

/// Sorts provisional keys by name, with an interface before an inline shape
/// of the same name.
fn sort_provisional(keys: &mut [LockKey]) {
    keys.sort_by(provisional_order);
}

/// The provisional order (lock design §3): the name's segments in turn, then
/// the kind — an interface before an inline shape of the same spelling. Two
/// segments of decimal digits compare as numbers, so `slots.2` comes before
/// `slots.10`; any other pair compares by bytes. A `.` sorts below every byte
/// of an identifier, so on a name with no digit-only segment this is the byte
/// order of the name.
fn provisional_order(a: &LockKey, b: &LockKey) -> std::cmp::Ordering {
    let (a_name, a_service) = key_parts(a);
    let (b_name, b_service) = key_parts(b);
    let mut a_segments = a_name.split('.');
    let mut b_segments = b_name.split('.');
    loop {
        match (a_segments.next(), b_segments.next()) {
            (Some(x), Some(y)) => {
                let order = if is_digits(x) && is_digits(y) {
                    // No leading zero, so a longer run is a greater number.
                    (x.len(), x).cmp(&(y.len(), y))
                } else {
                    x.cmp(y)
                };
                if order.is_ne() {
                    return order;
                }
            }
            (None, None) => return a_service.cmp(&b_service),
            (None, Some(_)) => return std::cmp::Ordering::Less,
            (Some(_), None) => return std::cmp::Ordering::Greater,
        }
    }
}

fn key_parts(key: &LockKey) -> (&str, bool) {
    match key {
        LockKey::Interface(name) => (name, false),
        LockKey::Service(name) => (name, true),
    }
}

fn is_digits(segment: &str) -> bool {
    !segment.is_empty() && segment.bytes().all(|byte| byte.is_ascii_digit())
}

/// The unit directory `ridl lock` takes, as the loader recorded it: the
/// parent directory of the lock file's path, which is the manifest directory
/// (plan decision PD-4), or `.` when the path has none.
fn unit_dir(lock_path: &str) -> String {
    match Path::new(lock_path).parent() {
        Some(dir) if !dir.as_os_str().is_empty() => dir.to_string_lossy().into_owned(),
        _ => ".".to_string(),
    }
}

/// The RIDL-409 message for a live entry with no declaration (lock design §4,
/// §8). The compiler reads no baseline, so it cannot tell a rename from a new
/// interface: with a declaration without an entry in the unit it names both
/// `--rename Old=New` and `--retire Old`, and with none it names
/// `--retire Old` alone. The `ridl check` desk check adds the label that
/// singles out one `--rename` when the baseline shows a same-shape candidate.
fn orphan_entry_message(key: &LockKey, unit_dir: &str, any_provisional: bool) -> String {
    let file = interface_lock::FILE_NAME;
    if any_provisional {
        format!(
            "`{key}` is a live entry of `{file}` with no declaration in the unit: run \
             `ridl lock {unit_dir} --rename {key}=New` when a declaration without an entry, \
             `New`, is this interface under a new name, or `ridl lock {unit_dir} --retire \
             {key}` when the interface is gone"
        )
    } else {
        format!(
            "`{key}` is a live entry of `{file}` with no declaration in the unit: run \
             `ridl lock {unit_dir} --retire {key}` to record that the interface is gone"
        )
    }
}

// ==========================================================================
// Constant evaluation (typl §6; Appendix E scalar rule — constants as bounds)
// ==========================================================================

/// A constant's value, resolved for use in range bounds and init values
/// (typl §6.1–§6.2): an exact numeric value, a boolean, a text value, or a
/// regex constant's source text (delimiters included).
///
/// Consumed by the init-derivation pass (task 15) through [`const_value`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ConstValue {
    Number(ExactValue),
    Bool(bool),
    Text(String),
    Regex(String),
}

/// The value of the constant named `name`, looked up in `res` and evaluated by
/// following `const = const` chains to a literal (typl §6.1). Returns `None`
/// when the name is not a constant, its value is malformed, or the chain hits a
/// cycle. Each minus in the chain negates the exact number it references.
///
/// Following a chain re-resolves each referenced constant in the package that
/// defines the constant holding the reference, so an imported constant is
/// evaluated in its own package's view. A `(package, name)` visited set breaks
/// cycles: a constant that references itself directly or transitively yields
/// `None` rather than looping forever.
///
/// Deviation from the task 14 interface, on record: the interface sketched
/// `const_value(res, name)`, but a constant's value lives in its source file,
/// reachable only through the salsa database — a bare `&Resolution` cannot read
/// it, and chain-following re-resolves packages. The database, workspace, and
/// embedded `ridl.std` are therefore threaded in. Task 15 runs inside
/// `check_package`, which already holds all three.
pub fn const_value(
    db: &dyn salsa::Database,
    ws: Workspace,
    std: Package,
    res: &Resolution,
    name: &str,
) -> Option<ConstValue> {
    let symbol = res.symbols.get(name)?.clone();
    let mut visited = HashSet::new();
    const_value_of_symbol(db, ws, std, symbol, &mut visited)
}

/// Evaluates the constant `symbol` names, following `const = const` chains.
/// `visited` carries the `(package, name)` pairs already seen, breaking cycles.
fn const_value_of_symbol(
    db: &dyn salsa::Database,
    ws: Workspace,
    std: Package,
    symbol: Symbol,
    visited: &mut HashSet<(String, String)>,
) -> Option<ConstValue> {
    if symbol.kind != SymbolKind::Const {
        return None;
    }
    if !visited.insert((symbol.package.clone(), symbol.name.clone())) {
        return None; // a const cycle — stop rather than loop
    }
    let source = source_file(db, symbol.file);
    let Definition::Const(decl) = source
        .definitions()
        .find(|definition| name_range(definition) == symbol.range)?
    else {
        return None;
    };
    match literal_kind(&decl.value()?) {
        LitKind::Number { value } => Some(ConstValue::Number(value)),
        LitKind::Bool(flag) => Some(ConstValue::Bool(flag)),
        LitKind::Str(text) => Some(ConstValue::Text(text)),
        LitKind::Regex(text) => Some(ConstValue::Regex(text)),
        LitKind::Reference(next) => {
            // The referenced constant resolves in the package that declares the
            // constant holding the reference (typl §3.2 name resolution).
            let package = const_package_handle(db, ws, std, &symbol.package)?;
            let resolution = resolve_package(db, ws, package, std);
            let next_symbol = resolution.symbols.get(&next.name)?.clone();
            let value = const_value_of_symbol(db, ws, std, next_symbol, visited)?;
            next.apply_sign(value).ok()
        }
        LitKind::Malformed => None,
    }
}

/// The package handle for the package of a resolved constant during
/// constant evaluation: the embedded `ridl.std`, or the loaded package of
/// that name — a workspace member (which includes the package under check)
/// or a package of a remote unit. The name comes from a resolved symbol,
/// never from source, so the import visibility was applied when the symbol
/// resolved ([`package_named`]).
fn const_package_handle(
    db: &dyn salsa::Database,
    ws: Workspace,
    std: Package,
    name: &str,
) -> Option<Package> {
    if name == std.name(db) {
        return Some(std);
    }
    package_of(db, ws, name.to_string())
}

// ==========================================================================
// The checker context
// ==========================================================================

pub(crate) struct Checker<'db> {
    pub(crate) db: &'db dyn salsa::Database,
    pub(crate) ws: Workspace,
    pub(crate) std: Package,
    pkg: Package,
    pub(crate) package_name: String,
    resolution: Resolution,
    pub(crate) file_ids: Vec<FileId>,
    pub(crate) current_file: usize,
    pub(crate) diagnostics: Vec<Diagnostic>,
    /// The resolved package timing default (ridl §9.1): the parsed
    /// `[defaults].timing` or the built-in `[100ms..1000ms]`, applied to every
    /// untimed signal and event.
    default_timing: timing::TimingSpec,
    /// The resolved command default (ridl §9.3): the parsed
    /// `[defaults].command_timing` or the built-in `[..1s]`, which supplies the
    /// response bound of every command that writes none.
    default_command_timing: timing::TimingSpec,
    /// The resolved query default (ridl §9.3): the parsed
    /// `[defaults].query_timing` or the built-in `[..3s]`, which supplies the
    /// response bound of every query that writes none.
    default_query_timing: timing::TimingSpec,
    /// The signals of the interface being lowered, typed for the contract
    /// environment — the names a `require` may read (ridl §13, expr-core §6).
    /// Set by [`Checker::lower_interface`] before its members are lowered and
    /// cleared after; empty everywhere else.
    interface_signals: Vec<(String, ExprType)>,
    /// The name the observer stubs of the interface being lowered are scoped
    /// to: the declared interface name, or a service's global
    /// name for an inline shape, which has no name of its own. Set and cleared
    /// alongside [`Checker::interface_signals`].
    interface_name: String,
    /// Whether the interface being lowered is `internal`, read by
    /// [`Checker::check_clause_exposure`]. Set and cleared alongside
    /// [`Checker::interface_signals`]; `false` for a service's inline shape,
    /// which is always public (ridl §14.5).
    interface_internal: bool,
    /// The lock key text of the interface shape being lowered (the catalog name
    /// of an interface, `service:` and the global name for an inline shape), the
    /// prefix of the key of each nested member it holds. Set and cleared
    /// alongside [`Checker::interface_name`].
    shape_lock_prefix: String,
    /// The nested members lowered so far, for [`CheckedPackage::nested_sites`].
    nested_sites: Vec<(String, Span)>,
    /// The package's resolved constants and enums (expr-core §6), built on the
    /// first contract clause of the package and reused for the rest.
    contract_vocabulary: Option<expr::ContractVocabulary>,
}

/// The primitive class a scalar constraint is validated against.
#[derive(Clone, Copy, PartialEq, Eq)]
enum BackingClass {
    Boolean,
    Integer,
    /// `float` and every unit backing (§5.1: the underlying primitive of a
    /// unit type is `float`).
    Float,
    Str,
    Bytes,
    /// The backing failed to parse; no constraint checks apply.
    Unknown,
}

/// The value domain a declared init must inhabit. Unresolved type targets
/// have resolver diagnostics; composite targets have no literal init syntax.
enum InitTarget {
    Scalar(BackingClass),
    Enum(Vec<ExactValue>),
    Composite,
    Unknown,
}

/// A lowered scalar constraint plus the exact bounds kept for init/const
/// validation.
struct ScalarParts {
    constraint: Option<v2::Constraint>,
    width: Option<v2::type_def::Width>,
    min: Option<ExactValue>,
    max: Option<ExactValue>,
}

impl ScalarParts {
    fn empty() -> Self {
        ScalarParts {
            constraint: None,
            width: None,
            min: None,
            max: None,
        }
    }
}

/// A constant reference in a literal position. The sign belongs to the use,
/// so it is applied after looking up the name in its defining package.
struct ConstRef {
    name: String,
    negated: bool,
}

enum ConstError {
    Unresolved,
    NonNumeric,
}

impl ConstRef {
    fn apply_sign(&self, value: ConstValue) -> Result<ConstValue, ConstError> {
        if !self.negated {
            return Ok(value);
        }
        match value {
            ConstValue::Number(value) => Ok(ConstValue::Number(ExactValue(-value.0))),
            _ => Err(ConstError::NonNumeric),
        }
    }
}

/// What a source literal holds.
enum LitKind {
    Number { value: ExactValue },
    Reference(ConstRef),
    Bool(bool),
    Str(String),
    Regex(String),
    Malformed,
}

/// Classifies a literal from its CST tokens. The raw token kind is kept —
/// `1` and `1.0` are one `ExactValue`, so form distinctions (the TYPL-105
/// integer-form-step check) must come from the token, never from the decimal
/// rendering.
fn literal_kind(literal: &ast::Literal) -> LitKind {
    if literal.true_token().is_some() {
        return LitKind::Bool(true);
    }
    if literal.false_token().is_some() {
        return LitKind::Bool(false);
    }
    if let Some(token) = literal.regex_token() {
        return LitKind::Regex(token.text().to_string());
    }
    if let Some(token) = literal.string_lit_token() {
        // The parser reports an invalid escape and a raw control character
        // (FORM-102).
        return match ridl_syntax::string_value(token.text()) {
            Ok(value) => LitKind::Str(value),
            Err(_) => LitKind::Malformed,
        };
    }
    if literal.int_number_token().is_some() || literal.float_number_token().is_some() {
        return match ExactValue::parse(&significant_text(literal.syntax())) {
            Some(value) => LitKind::Number { value },
            None => LitKind::Malformed,
        };
    }
    if let Some(token) = literal.ident_token() {
        return LitKind::Reference(ConstRef {
            name: token.text().to_string(),
            negated: literal.minus_token().is_some(),
        });
    }
    LitKind::Malformed
}

/// A resolved-or-not type reference.
enum PathTarget {
    Symbol(Symbol),
    /// Unresolved; carries the written text for honest lowering. The
    /// description-first diagnostic was already emitted.
    Unresolved(String),
}

/// The result of lowering one field type: the IR type plus the exact scalar
/// bounds when the type is a scalar (used to validate a declared init).
struct LoweredType {
    ty: v2::FieldType,
    /// Exact numeric bounds when the field type is a numeric scalar, used to
    /// validate a numeric declared init (TYPL-109).
    scalar_bounds: Option<(Option<ExactValue>, Option<ExactValue>)>,
    /// Scalar constraints for init validation: numeric step, or string/bytes
    /// length bounds and `matches` pattern, for both inline and named types.
    /// Exact numeric range bounds are retained separately in `scalar_bounds`.
    init_constraint: Option<v2::Constraint>,
}

impl LoweredType {
    fn plain(ty: v2::FieldType) -> Self {
        LoweredType {
            ty,
            scalar_bounds: None,
            init_constraint: None,
        }
    }
}

/// Which pinned name transform a pair of names collided under (RIDL-149,
/// ADR-0016 decision 3 as amended).
///
/// `snake_case` and `camel_case` are incomparable — neither collision set
/// contains the other — so a namespace projected through both is checked
/// under both, and the diagnostic has to say which projection is the
/// problem. A `camel_case`-only collision is a Rust defect (one enum, two
/// variants of one name); a `snake_case`-only collision is a refusal from
/// both wire backends. `pascal_case` is `camel_case` of `snake_case`, so its
/// collision set contains `snake_case`'s: an enum's values are checked under
/// `pascal_case` alone, and the diagnostic names that one transform.
enum Collision {
    /// The two names this report mentions project to this one snake_case
    /// identifier. It states nothing about their CamelCase projections: they
    /// may share one of those too. A third arm forces exactly that — in
    /// `XY`, `x_y`, `xY` the arm `xY` is reported against `x_y` under
    /// snake_case, and those two also share the CamelCase projection `XY`,
    /// which was already reported against `XY` itself.
    Snake(String),
    /// The two names this report mentions project to this one CamelCase
    /// identifier. As with [`Collision::Snake`], it states nothing about the
    /// other transform.
    Camel(String),
    /// The two names this report mentions collide under both transforms —
    /// the same earlier name is the first under each.
    Both { snake: String, camel: String },
    /// The two names this report mentions project to this one PascalCase
    /// identifier — an enum's values, checked under `pascal_case` alone
    /// because its collision set contains `snake_case`'s.
    Pascal(String),
}

impl Checker<'_> {
    // --- plumbing ---------------------------------------------------------

    fn diag(&mut self, code: DiagCode, severity: Severity, range: TextRange, message: String) {
        self.diagnostics.push(Diagnostic {
            code,
            severity,
            message,
            primary: Span {
                file: self.file_ids[self.current_file],
                range,
            },
            labels: Vec::new(),
            fixits: Vec::new(),
        });
    }

    fn error(&mut self, code: DiagCode, range: TextRange, message: String) {
        self.diag(code, Severity::Error, range, message);
    }

    /// An error with one secondary label, pointing at the declaration the
    /// reader has to look at to understand the primary one — the shape
    /// RIDL-140 established for a name collision ("`x` is first declared
    /// here"). Both spans are in the file being checked.
    fn error_with_label(
        &mut self,
        code: DiagCode,
        range: TextRange,
        message: String,
        label_range: TextRange,
        label: String,
    ) {
        let file = self.file_ids[self.current_file];
        self.diagnostics.push(Diagnostic {
            code,
            severity: Severity::Error,
            message,
            primary: Span { file, range },
            labels: vec![Label {
                span: Span {
                    file,
                    range: label_range,
                },
                message: label,
            }],
            fixits: Vec::new(),
        });
    }

    pub(crate) fn warning(&mut self, code: DiagCode, range: TextRange, message: String) {
        self.diag(code, Severity::Warning, range, message);
    }

    pub(crate) fn info(&mut self, code: DiagCode, range: TextRange, message: String) {
        self.diag(code, Severity::Info, range, message);
    }

    /// Whether a declaration (typl definition or ridl interface) is the
    /// resolver's first-wins winner for its name — the one occurrence the
    /// checker processes (ADR-0007 decision 6).
    pub(crate) fn is_winner(&self, file: InputFile, declaration: &impl HasName) -> bool {
        let Some(name) = declared_name(declaration) else {
            return false;
        };
        match self.resolution.symbols.get(&name) {
            Some(symbol) => {
                symbol.package == self.package_name
                    && symbol.file == file
                    && symbol.range == name_range(declaration)
            }
            None => false,
        }
    }

    /// The package handle for the package of a resolved symbol, or of a
    /// canonical IR reference: the checked package itself, the embedded
    /// `ridl.std`, or the loaded package of that name — a workspace member
    /// or a package of a remote unit. A package path written in source goes
    /// through [`package_named`] instead, which applies the import
    /// visibility of ADR-0002 §5.
    pub(crate) fn package_handle(&self, name: &str) -> Option<Package> {
        if name == self.package_name {
            return Some(self.pkg);
        }
        if name == self.std.name(self.db) {
            return Some(self.std);
        }
        package_of(self.db, self.ws, name.to_string())
    }

    /// The IR canonical form of a resolved reference: bare for same-package,
    /// fully qualified for cross-package — never an import alias.
    pub(crate) fn canonical_ref(&self, symbol: &Symbol) -> String {
        if symbol.package == self.package_name {
            symbol.name.clone()
        } else {
            format!("{}.{}", symbol.package, symbol.name)
        }
    }

    /// Resolves a type path, emitting the T6 description-first messages: an
    /// unknown name draws TYPL-011 (typl §16.1); a non-type where a type is
    /// expected still has no §16 code.
    fn resolve_type_path(&mut self, path: &ast::PathType) -> PathTarget {
        let written = significant_text(path.syntax());
        let range = path.syntax().text_range();
        match self.lookup_path(path) {
            Some(symbol) if symbol.kind == SymbolKind::Const => {
                self.error(
                    DiagCode::NONE,
                    range,
                    format!("expected a type, but `{written}` names a constant"),
                );
                PathTarget::Unresolved(written)
            }
            // An interface is not a type: it has no values, so it cannot sit
            // in payload, field, or parameter position (ridl §14.0).
            Some(symbol) if symbol.kind == SymbolKind::Interface => {
                self.error(
                    DiagCode::NONE,
                    range,
                    format!("expected a type, but `{written}` names an interface"),
                );
                PathTarget::Unresolved(written)
            }
            // A service is not a type either (ADR-0034 decision 2).
            Some(symbol) if symbol.kind == SymbolKind::Service => {
                self.error(
                    DiagCode::NONE,
                    range,
                    format!("expected a type, but `{written}` names a service"),
                );
                PathTarget::Unresolved(written)
            }
            Some(symbol) => PathTarget::Symbol(symbol),
            // A qualified path into a loaded package the checked package
            // cannot see (a remote package no key of its view pins) draws
            // the error an `import` of that package draws, not TYPL-011.
            None => {
                match self.hidden_package_reason(path) {
                    Some(reason) => self.error(
                        DiagCode::NONE,
                        range,
                        format!("unresolved reference `{written}`: {reason}"),
                    ),
                    None => self.error(
                        DiagCode::TYPL_011,
                        range,
                        format!("unknown type name `{written}`"),
                    ),
                }
                PathTarget::Unresolved(written)
            }
        }
    }

    /// Resolves a path silently against the checked package's own view.
    pub(crate) fn lookup_path(&self, path: &ast::PathType) -> Option<Symbol> {
        self.lookup_path_in(&self.resolution, path)
    }

    /// Why a qualified `path` names a loaded package the checked package
    /// cannot see ([`hidden_package_reason`]), or `None` for a bare path and
    /// for a package that is visible or not loaded.
    fn hidden_package_reason(&self, path: &ast::PathType) -> Option<String> {
        let qualified = path.qualified_name()?;
        let mut segments = qualified_segments(&qualified);
        if segments.len() < 2 {
            return None;
        }
        segments.pop();
        hidden_package_reason(self.db, self.ws, self.pkg, &segments.join("."))
    }

    /// Resolves a path silently in a given package view: a single segment is a
    /// bare name in that view; a longer path is a fully qualified
    /// `pkg.Name` reference (typl §3.2 — no import needed), which names an
    /// `internal` declaration only when the viewing package owns it (§3.3).
    pub(crate) fn lookup_path_in(
        &self,
        resolution: &Resolution,
        path: &ast::PathType,
    ) -> Option<Symbol> {
        let qualified = path.qualified_name()?;
        let mut segments = qualified_segments(&qualified);
        if segments.is_empty() {
            return None;
        }
        if segments.len() == 1 {
            return resolution.symbols.get(&segments[0]).cloned();
        }
        let name = segments.pop().expect("length checked above");
        let package_path = segments.join(".");
        // The path is read in `resolution`'s view, so the package it names
        // is the one visible from that view's package (ADR-0002 §5).
        let viewer = self.package_handle(&resolution.package)?;
        let target = package_named(self.db, self.ws, self.std, viewer, &package_path)?;
        let symbol = declared_symbols(self.db, target).get(&name).cloned()?;
        // An `internal` declaration is visible only to its own package (typl
        // §3.3). The path is interpreted in `resolution`'s view, so the owner
        // that matters is the viewing package, not the checked package.
        if symbol.internal && symbol.package != resolution.package {
            return None;
        }
        Some(symbol)
    }

    /// Finds the AST definition a symbol points at (its file and name range).
    pub(crate) fn find_definition(&self, symbol: &Symbol) -> Option<Definition> {
        let source = source_file(self.db, symbol.file);
        source
            .definitions()
            .find(|definition| name_range(definition) == symbol.range)
    }

    fn const_type_kind(&self, resolution: &Resolution, name: &str) -> Option<SymbolKind> {
        let symbol = resolution.symbols.get(name)?;
        Some(self.const_named_type(symbol)?.kind)
    }

    /// Resolve a reference in the package where it is written. An enum has
    /// an integer representation but its values cannot be negated (§2.4).
    fn const_value_in(
        &self,
        package: Package,
        reference: &ConstRef,
    ) -> Result<ConstValue, ConstError> {
        let resolution = resolve_package(self.db, self.ws, package, self.std);
        if reference.negated
            && matches!(
                self.const_type_kind(&resolution, &reference.name),
                Some(SymbolKind::Enum | SymbolKind::EnumSet)
            )
        {
            return Err(ConstError::NonNumeric);
        }
        let value = const_value(self.db, self.ws, self.std, &resolution, &reference.name)
            .ok_or(ConstError::Unresolved)?;
        reference.apply_sign(value)
    }

    /// The regex source of a named regex constant, resolved in the checked
    /// package's view, plus its canonical reference.
    fn const_regex_value(&self, reference: &ConstRef) -> Option<(String, String)> {
        self.const_regex_value_in(self.pkg, reference)
    }

    fn const_regex_value_in(
        &self,
        package: Package,
        reference: &ConstRef,
    ) -> Option<(String, String)> {
        let resolution = resolve_package(self.db, self.ws, package, self.std);
        let symbol = resolution.symbols.get(&reference.name)?.clone();
        if symbol.kind != SymbolKind::Const {
            return None;
        }
        let canonical = self.canonical_ref(&symbol);
        // Follow `const Q = R` chains, so that a chained regex constant
        // resolves like its target.
        match self.const_value_in(package, reference).ok()? {
            ConstValue::Regex(text) => Some((text, canonical)),
            _ => None,
        }
    }

    /// The numeric value of a scalar literal in the checked package's context:
    /// a number directly, or a named constant resolved through the const chain.
    /// Silent — a bound that must report an unresolved constant uses
    /// [`Checker::resolve_range_bound`] instead.
    fn numeric_literal(&self, literal: &ast::Literal) -> Option<ExactValue> {
        self.numeric_literal_in(self.pkg, literal)
    }

    fn numeric_literal_in(&self, package: Package, literal: &ast::Literal) -> Option<ExactValue> {
        match literal_kind(literal) {
            LitKind::Number { value } => Some(value),
            LitKind::Reference(reference) => match self.const_value_in(package, &reference).ok()? {
                ConstValue::Number(value) => Some(value),
                _ => None,
            },
            _ => None,
        }
    }

    /// A written bound that fails to resolve defers width inference. Report
    /// TYPL-105 for a non-numeric constant and a codeless error for a name
    /// without a constant value (§5.3).
    fn resolve_range_bound(&mut self, literal: &ast::Literal) -> Option<ExactValue> {
        self.resolve_bound(literal, "range bound")
    }

    /// [`Checker::resolve_range_bound`] for the bound that `what` names in the
    /// report on an unresolved or non-numeric constant.
    fn resolve_bound(&mut self, literal: &ast::Literal, what: &str) -> Option<ExactValue> {
        match literal_kind(literal) {
            LitKind::Number { value } => Some(value),
            LitKind::Reference(reference) => match self.const_value_in(self.pkg, &reference) {
                Ok(ConstValue::Number(value)) => Some(value),
                Ok(_) | Err(ConstError::NonNumeric) => {
                    let name = reference.name;
                    self.error(
                        DiagCode::TYPL_105,
                        literal.syntax().text_range(),
                        format!("{what} constant `{name}` is not numeric"),
                    );
                    None
                }
                Err(ConstError::Unresolved) => {
                    let name = reference.name;
                    self.error(
                        DiagCode::NONE,
                        literal.syntax().text_range(),
                        format!("unknown constant `{name}` in {what}"),
                    );
                    None
                }
            },
            _ => None,
        }
    }

    // --- declarations -----------------------------------------------------

    /// TYPL-405: a `@deprecated` with no reason string on the carrier `name`,
    /// reported at `range`. Every carrier whose IR message has a `deprecated`
    /// field — a declaration, an interaction, an interface, a service and a
    /// struct field — is still marked deprecated, with an empty reason.
    fn deprecated_without_reason(
        &mut self,
        doc_info: &docs::DocInfo,
        name: &str,
        range: TextRange,
    ) {
        if doc_info.deprecated_missing_reason() {
            self.warning(
                DiagCode::TYPL_405,
                range,
                format!("`@deprecated` on `{name}` has no reason string"),
            );
        }
    }

    /// The IR `links` and `see` of a carrier's doc (typl §14, ADR-0026): every
    /// link candidate and `@see` target is resolved, a resolved one is stored,
    /// and each one that is not is TYPL-401 at the candidate's span, with the
    /// reason.
    fn doc_links(&mut self, doc_info: &docs::DocInfo) -> (Vec<v2::DocLink>, Vec<v2::DocLink>) {
        let resolved = resolve_doc_info(
            self.db,
            self.ws,
            self.std,
            self.pkg,
            &self.resolution,
            doc_info,
        );
        for (range, message) in resolved.broken {
            self.warning(DiagCode::TYPL_401, range, message);
        }
        (resolved.links, resolved.see)
    }

    /// Resolves the doc links of a struct, enum or union `reserved` entry for
    /// the diagnostics alone (typl §14, ADR-0026): the entry is a carrier, but
    /// the IR `Reserved` message has no doc field, so nothing is stored. An
    /// interface tombstone lowers as a `Decl` and keeps its doc there.
    fn reserved_doc_links(&mut self, entry: &ast::ReservedEntry) {
        let doc_info = docs::scan(&entry.doc_comments());
        self.doc_links(&doc_info);
    }

    fn lower_definition(&mut self, definition: &Definition) -> Option<v2::Decl> {
        let name = declared_name(definition)?;
        let kind = match definition {
            Definition::Type(decl) => v2::decl::Kind::TypeDef(self.lower_type(&name, decl)),
            Definition::Const(decl) => v2::decl::Kind::ConstDef(self.lower_const(&name, decl)),
            Definition::Struct(decl) => v2::decl::Kind::StructDef(self.lower_struct(decl)),
            Definition::Enum(decl) => v2::decl::Kind::EnumDef(self.lower_enum(decl)),
            Definition::EnumSet(decl) => v2::decl::Kind::EnumSetDef(self.lower_enum_set(decl)),
            Definition::Union(decl) => v2::decl::Kind::UnionDef(self.lower_union(decl)),
        };
        // TYPL-212: `error` is failure vocabulary for composites only
        // (typl §10.1) — struct, enum, union.
        let not_composite = match definition {
            Definition::Type(_) => Some("a `type`"),
            Definition::Const(_) => Some("a `const`"),
            Definition::EnumSet(_) => Some("an `enumset`"),
            Definition::Struct(_) | Definition::Enum(_) | Definition::Union(_) => None,
        };
        if definition.is_error()
            && let Some(what) = not_composite
        {
            self.error(
                DiagCode::TYPL_212,
                name_range(definition),
                format!("`error` is not valid on {what} declaration — only `struct`, `enum`, and `union`"),
            );
        }
        let visibility = if definition.is_internal() {
            v2::Visibility::Internal
        } else {
            v2::Visibility::Public
        };

        // Doc-comment body, @labels, @deprecated and @since (typl §14,
        // ADR-0026). TYPL-405 warns when @deprecated carries no reason string;
        // the other doc lints run in `doc_lint`.
        let doc_info = docs::scan(&definition.doc_comments());
        let (links, see) = self.doc_links(&doc_info);
        self.deprecated_without_reason(&doc_info, &name, name_range(definition));

        Some(v2::Decl {
            limit: None,
            name,
            visibility: visibility as i32,
            is_error: definition.is_error(),
            doc: doc_info.doc,
            labels: doc_info.labels,
            deprecated: doc_info.deprecated,
            // Package-level declarations carry no interaction ordinal
            // (ridl §11).
            ordinal: 0,
            kind: Some(kind),
            links,
            see,
            since: doc_info.since,
        })
    }

    /// TYPL-005 and RIDL-143: a public declaration must not expose an
    /// `internal` one (typl §3.3, ridl §14.5). One pass over the file's
    /// top-level items, whatever their kind — which is the fix for issue #161.
    /// The rule used to be a step of the typl definition lowering, so the two
    /// declaration kinds of the interaction layer, `interface` and `service`,
    /// were never checked at all: a public interface could carry an `internal`
    /// payload (the Rust backend then emits a `pub` trait over a `pub(crate)`
    /// type, which fails any consumer build under `-D warnings`) and a public
    /// service could publish an `internal` interface. Driving the pass off the
    /// syntax tree's own top-level children rather than off a list of lowering
    /// calls is what makes the omission unrepresentable: a declaration kind
    /// added later inherits the check without being wired to it.
    ///
    /// `package` and `import` headers name no type and carry no constraint, so
    /// they contribute no exposure position and need no exclusion of their own.
    ///
    /// Only same-package `internal` declarations are reachable — a foreign
    /// `internal` name never resolves (typl §3.3), so it cannot leak here. An
    /// `internal` item is exempt in full: package-private declarations may
    /// reference each other freely, and both sides then generate
    /// package-private code (ADR-0008 decision 7).
    ///
    /// Two known limits, both deliberate:
    ///
    /// - **Duplicate declarations report once each.** The lowering loop
    ///   consults `is_winner` and lowers only the resolver's winner (ADR-0007
    ///   decision 6); this pass has no typed node to ask, so a losing duplicate
    ///   that also crosses the boundary reports too. Every such diagnostic is a
    ///   true statement about the source, and the file already carries TYPL-009,
    ///   so the cost is one extra line on input that is rejected anyway —
    ///   cheaper than reintroducing a per-kind test to suppress it.
    /// - **An attribute value is not scanned.** `attr_value` parses a constant
    ///   reference, but every attribute key on an interaction currently draws
    ///   FORM-106/-107, so no such value survives to be published. ADR-0008
    ///   decision 13 anticipates a consumable key; the position becomes real
    ///   with the first one, and belongs in the [`ast::Literal`] arm below.
    fn check_exposure(&mut self, source: &ast::SourceFile) {
        for item in source.syntax().children() {
            if item
                .children_with_tokens()
                .any(|element| element.kind() == SyntaxKind::InternalKw)
            {
                continue;
            }
            // A declaration the parser recovered without a name does not lower
            // (FORM-101 is already reported), so it is not checked either.
            let Some(name) = item_declared_name(&item) else {
                continue;
            };
            self.report_exposures(&item, &name);
        }
    }

    /// Every `internal` name the public top-level item `item` reads, reported
    /// at the position that reads it. Three position families reach here:
    ///
    /// - a named-type reference ([`ast::PathType`]) — a typl field, arm, map
    ///   key or value, or enumset backing, and every ridl type position: a
    ///   signal, event or fixed payload, a command or query parameter, a query
    ///   return, a tuple-return field, an array element, a stream element, and
    ///   either arm of an inline `T | E`;
    /// - the same node in a service's shape position, where the resolved symbol
    ///   is an interface rather than a type — RIDL-143;
    /// - a bounds constant, an `Ident` inside a `Literal` under a scalar
    ///   `Constraint` or a collection length `Bound`.
    ///
    /// The fourth family — a constant or enum type named by a `require`/`ensure`
    /// clause — is **not** here. Deciding whether such a name resolves to the
    /// package vocabulary at all needs the clause's own scope, which binds
    /// parameters, `result` and (in a `require` only) the interface's signals
    /// ahead of it; that scope is built in [`Checker::lower_contracts`], so the
    /// check lives there and calls [`Checker::report_exposure`]. Re-deriving
    /// the binding order from the syntax here was tried and was wrong: it
    /// missed that an `ensure` scope carries no signals, so a signal named like
    /// an `internal` constant silently suppressed the diagnostic.
    fn report_exposures(&mut self, item: &ridl_syntax::SyntaxNode, decl_name: &str) {
        // Collect exposures first (immutable resolver reads), then report.
        let mut exposures: Vec<(DiagCode, TextRange, &'static str, String)> = Vec::new();
        for descendant in item.descendants() {
            if let Some(path) = ast::PathType::cast(descendant.clone()) {
                if let Some(symbol) = self.lookup_path(&path)
                    && symbol.internal
                    && symbol.package == self.package_name
                {
                    let range = path.syntax().text_range();
                    if symbol.kind == SymbolKind::Interface {
                        // A service's shape is the one position where an
                        // interface legally sits (ridl §14.5). Anywhere else
                        // `resolve_type_path` has already said that an
                        // interface is not a type, which is the defect to fix
                        // first, so exposure is not piled on top of it.
                        //
                        // This is the one kind-specific test in the pass, and
                        // it is a known limit: a later profile that introduces
                        // another interface-naming position — rsdl's
                        // `component … provides Iface` is the expected one —
                        // inherits the TYPL-005 arm of this walk but not
                        // RIDL-143, and will need its parent kind listed here.
                        // That is the forgotten-wiring shape this pass exists
                        // to remove, surviving in exactly one place because the
                        // grammar gives no way to ask "may an interface sit
                        // here?".
                        if path
                            .syntax()
                            .parent()
                            .is_some_and(|parent| parent.kind() == SyntaxKind::ServiceDef)
                        {
                            exposures.push((
                                DiagCode::RIDL_143,
                                range,
                                "interface",
                                symbol.name.clone(),
                            ));
                        }
                    } else {
                        exposures.push((DiagCode::TYPL_005, range, "type", symbol.name.clone()));
                    }
                }
                continue;
            }
            // A bounds constant (typl §3.3): an `Ident` inside a `Literal`
            // sitting in a scalar `Constraint` or a collection length `Bound`.
            // The two are structurally distinct nodes for one rule — a
            // constraint nests under the type, a length bound is a direct child
            // of the `ArrayType`/`MapType` — so both are named here. An init
            // value is deliberately neither: §3.3 lists bounds constants and
            // stops there.
            if let Some(literal) = ast::Literal::cast(descendant)
                && literal.syntax().ancestors().any(|ancestor| {
                    matches!(ancestor.kind(), SyntaxKind::Constraint | SyntaxKind::Bound)
                })
                && let LitKind::Reference(reference) = literal_kind(&literal)
                && let Some(symbol) = self.resolution.symbols.get(&reference.name)
                && symbol.internal
                && symbol.package == self.package_name
            {
                exposures.push((
                    DiagCode::TYPL_005,
                    literal.syntax().text_range(),
                    "constant",
                    symbol.name.clone(),
                ));
            }
        }
        for (code, range, noun, exposed) in exposures {
            self.report_exposure(code, range, noun, &exposed, decl_name);
        }
    }

    /// One exposure diagnostic. Shared by the syntax pass above and by
    /// [`Checker::lower_contracts`], so the two positions that can report an
    /// exposure cannot drift in wording or in code.
    fn report_exposure(
        &mut self,
        code: DiagCode,
        range: TextRange,
        noun: &str,
        exposed: &str,
        decl_name: &str,
    ) {
        let message = if code == DiagCode::RIDL_143 {
            format!(
                "service `{decl_name}` publishes internal {noun} `{exposed}` — a service is a global published contract and takes no `internal` modifier, so its shape must be public: drop `internal` from `{exposed}`, or give the service an inline shape (ridl §14.5)"
            )
        } else {
            format!(
                "public `{decl_name}` exposes internal {noun} `{exposed}` — a public declaration may name only public declarations, so that the contract surface is fully importable (typl §3.3)"
            )
        };
        self.error(code, range, message);
    }

    fn lower_type(&mut self, name: &str, decl: &ast::TypeDef) -> v2::TypeDef {
        let (backing, class) = self.lower_backing(decl.backing());
        let span = decl
            .backing()
            .map(|backing| backing.syntax().text_range())
            .unwrap_or_else(|| name_range(decl));
        let parts = self.lower_scalar(class, decl.constraint(), span);
        let named = self.resolution.symbols.get(name).cloned();
        let (declared_init, declared) = self.lower_declared_init(
            decl.init_value(),
            &parts,
            &InitTarget::Scalar(class),
            named.as_ref(),
            DiagCode::TYPL_109,
        );
        let mut type_def = v2::TypeDef {
            backing,
            constraint: parts.constraint,
            declared_init,
            init: declared,
            width: parts.width,
        };
        // A type without a declared `= value` derives its init from the
        // §5.8 table. A named type whose init is not derivable (a string/bytes
        // type forbidding length 0, a `matches`-typed one, or a float whose grid
        // has no finite derived value) is reported as TYPL-115 (info).
        // A consumer that requires an init escalates it.
        if type_def.init.is_none() {
            let derived = init::derive_type_init(&type_def);
            if !derived.derivable {
                self.info(
                    DiagCode::TYPL_115,
                    name_range(decl),
                    format!("type `{name}` has no derivable init value and no declared `= value`"),
                );
            }
            type_def.init = Some(derived);
        }
        type_def
    }

    fn lower_backing(
        &mut self,
        backing: Option<ast::Backing>,
    ) -> (Option<v2::Backing>, BackingClass) {
        match backing {
            None => (None, BackingClass::Unknown),
            Some(ast::Backing::Primitive(node)) => {
                let (primitive, class) = primitive_of(&node);
                (
                    Some(v2::Backing {
                        kind: Some(v2::backing::Kind::Primitive(primitive as i32)),
                    }),
                    class,
                )
            }
            Some(ast::Backing::Unit(node)) => {
                let written = significant_text(node.syntax());
                let unit = match parse_ucum(&written) {
                    Ok(expr) => expr.canonical,
                    Err(_) => {
                        // TYPL-110; the raw source text is carried so tools can
                        // still show what was written.
                        self.error(
                            DiagCode::TYPL_110,
                            node.syntax().text_range(),
                            format!("unknown or malformed UCUM unit expression `{written}`"),
                        );
                        written
                    }
                };
                (
                    Some(v2::Backing {
                        kind: Some(v2::backing::Kind::Unit(unit)),
                    }),
                    BackingClass::Float,
                )
            }
        }
    }

    fn lower_const(&mut self, name: &str, decl: &ast::ConstDef) -> v2::ConstDef {
        let value_literal = decl.value();
        let value_kind = value_literal.as_ref().map(literal_kind);
        let value_range = value_literal
            .as_ref()
            .map(|literal| literal.syntax().text_range())
            .unwrap_or_default();

        // The declared type: a primitive keyword as written, or a named-type
        // reference in canonical form. Absent for regex constants. The resolved
        // named-type symbol is kept for the §5.7 nominal identity check.
        let mut bounds: Option<(Option<ExactValue>, Option<ExactValue>, String)> = None;
        let mut target_type: Option<Symbol> = None;
        let mut named_type: Option<Symbol> = None;
        let type_ref = decl.type_ref().map(|path| {
            if let Some(keyword) = primitive_path_keyword(&path) {
                return keyword;
            }
            match self.resolve_type_path(&path) {
                PathTarget::Symbol(symbol) => {
                    let canonical = self.canonical_ref(&symbol);
                    if symbol.kind == SymbolKind::Type {
                        if let Some((min, max)) = self.named_scalar_bounds(&symbol) {
                            bounds = Some((min, max, canonical.clone()));
                        }
                        target_type = Some(symbol.clone());
                    }
                    named_type = Some(symbol);
                    canonical
                }
                PathTarget::Unresolved(written) => written,
            }
        });

        // TYPL-108, §5.7 nominal identity: a const of a named type is never
        // initialized from a value of another named type. A value that
        // references a const of a different named type, directly or through
        // constants with no declared type, is the reachable case.
        let nominal_reported = if let (Some(LitKind::Reference(reference)), Some(target)) =
            (&value_kind, &named_type)
            && let Some((target_display, source_display)) =
                self.nominal_init_violation(target, &reference.name)
        {
            let source_name = &reference.name;
            self.error(
                DiagCode::TYPL_108,
                value_range,
                format!(
                    "const `{name}` of type `{target_display}` cannot be initialized from `{source_name}` of type `{source_display}` — nominal types are not interchangeable (§5.7)",
                ),
            );
            true
        } else {
            false
        };

        // TYPL-106: constants use I-Regexp too, with at most 250 nested groups
        // and quantifier bounds compared as exact integers.
        if let Some(LitKind::Regex(text)) = &value_kind {
            self.validate_regex(text, value_range);
        }

        // TYPL-108: the value is a value of the declared type (§6.1), for a
        // primitive and for a named type.
        // No reference says which values an enum set constant takes, so its
        // value is not checked.
        let declared = match (&named_type, type_ref.as_deref()) {
            (Some(symbol), _) if symbol.kind == SymbolKind::EnumSet => None,
            (Some(symbol), _) => Some(self.symbol_init_target(symbol)),
            (None, Some(keyword)) => primitive_keyword_class(keyword).map(InitTarget::Scalar),
            (None, None) => None,
        };

        // Resolve once before checking the value and storing it in the IR.
        // On failure retain the written reference, including its sign, for
        // partial IR and the catalog hash (ADR-0014).
        let value_kind = match value_kind {
            Some(LitKind::Reference(reference)) => {
                match self.const_value_in(self.pkg, &reference) {
                    Ok(ConstValue::Number(value)) => Some(LitKind::Number { value }),
                    Ok(ConstValue::Bool(flag)) => Some(LitKind::Bool(flag)),
                    Ok(ConstValue::Text(text)) => Some(LitKind::Str(text)),
                    Ok(ConstValue::Regex(text)) => Some(LitKind::Regex(text)),
                    Err(error) => {
                        // An untyped alias of an enum set constant retains the
                        // same unchecked value as the declaration it names.
                        let unchecked_alias = type_ref.is_none()
                            && self.const_type_kind(&self.resolution, &reference.name)
                                == Some(SymbolKind::EnumSet);
                        if !nominal_reported
                            && (reference.negated
                                || declared.is_some()
                                || (type_ref.is_none() && !unchecked_alias))
                        {
                            let source = &reference.name;
                            let message = match error {
                                ConstError::NonNumeric => format!(
                                    "const `{name}` cannot negate `{source}`, which is not numeric"
                                ),
                                ConstError::Unresolved => format!(
                                    "const `{name}` reference `{source}` does not resolve to a constant value"
                                ),
                            };
                            self.error(DiagCode::TYPL_108, value_range, message);
                        }
                        None
                    }
                }
            }
            other => other,
        };

        if !nominal_reported
            && let (Some(LitKind::Number { value }), Some((min, max, type_name))) =
                (&value_kind, &bounds)
            && out_of_bounds(value, min.as_ref(), max.as_ref())
        {
            self.error(
                DiagCode::TYPL_108,
                value_range,
                format!(
                    "const `{name}` value {} outside `{type_name}` range [{}, {}]",
                    value.to_decimal_string(),
                    render_bound(min.as_ref()),
                    render_bound(max.as_ref()),
                ),
            );
        }

        // An open enum also takes a value it does not declare (§8.1). Only
        // an init is restricted to the declared values.
        let open_enum = named_type.as_ref().is_some_and(|symbol| {
            matches!(
                self.find_definition(symbol),
                Some(Definition::Enum(decl)) if decl.is_open()
            )
        });
        if !nominal_reported && let (Some(declared), Some(kind)) = (&declared, &value_kind) {
            let valid = match (declared, kind) {
                // The parser reports a malformed literal.
                (_, LitKind::Malformed)
                | (InitTarget::Unknown | InitTarget::Scalar(BackingClass::Unknown), _) => true,
                (InitTarget::Scalar(BackingClass::Boolean), LitKind::Bool(_))
                | (InitTarget::Scalar(BackingClass::Float), LitKind::Number { .. }) => true,
                (InitTarget::Scalar(BackingClass::Integer), LitKind::Number { value }) => {
                    value.0.is_integer()
                }
                // A regex constant may declare `string` or `bytes`.
                (
                    InitTarget::Scalar(BackingClass::Str | BackingClass::Bytes),
                    LitKind::Str(_) | LitKind::Regex(_),
                ) => true,
                (InitTarget::Enum(values), LitKind::Number { value }) => {
                    values.contains(value)
                        || (open_enum && value.0.is_integer() && !outside_int64(value))
                }
                _ => false,
            };
            if !valid {
                let type_name = type_ref.as_deref().unwrap_or_default();
                let message = match (kind, declared) {
                    (_, InitTarget::Enum(_)) => format!(
                        "const `{name}` value is not one of `{type_name}`'s declared integer values"
                    ),
                    (_, InitTarget::Composite) => format!(
                        "const `{name}` cannot have the type `{type_name}`, which has no literal syntax"
                    ),
                    (_, InitTarget::Scalar(class)) => format!(
                        "const `{name}` does not have `{type_name}`'s {} value kind",
                        primitive_noun(*class)
                    ),
                    (_, InitTarget::Unknown) => unreachable!("an unknown type accepts every value"),
                };
                self.error(DiagCode::TYPL_108, value_range, message);
            } else if let (
                Some(symbol),
                InitTarget::Scalar(class @ (BackingClass::Str | BackingClass::Bytes)),
                LitKind::Str(text),
            ) = (&named_type, declared, kind)
            {
                let parts = self.payload_scalar_parts(symbol);
                self.check_string_init(
                    text,
                    &parts,
                    *class == BackingClass::Bytes,
                    value_range,
                    DiagCode::TYPL_108,
                    &format!("const `{name}`"),
                );
            }
        }

        // TYPL-108: an integer constant is an `int64` (§4.2). A value that
        // also violates the declared range is reported above.
        let integer_constant = type_ref.as_deref() == Some("integer")
            || target_type.as_ref().is_some_and(|target| {
                matches!(
                    self.symbol_init_target(target),
                    InitTarget::Scalar(BackingClass::Integer)
                )
            });
        if !nominal_reported
            && integer_constant
            && let Some(LitKind::Number { value }) = &value_kind
            && value.0.is_integer()
            && outside_int64(value)
            && bounds
                .as_ref()
                .is_none_or(|(min, max, _)| !out_of_bounds(value, min.as_ref(), max.as_ref()))
        {
            self.error(
                DiagCode::TYPL_108,
                value_range,
                format!(
                    "const `{name}` value {} is outside the `int64` domain `[-2^63..2^63-1]`",
                    value.to_decimal_string()
                ),
            );
        }

        let float_constant = type_ref.as_deref() == Some("float")
            || target_type.as_ref().is_some_and(|target| {
                matches!(
                    self.symbol_init_target(target),
                    InitTarget::Scalar(BackingClass::Float)
                )
            });
        if !nominal_reported
            && float_constant
            && let Some(LitKind::Number { value }) = &value_kind
            && !init::float_in_finite_domain(value)
        {
            self.error(
                DiagCode::TYPL_108,
                value_range,
                format!("const `{name}` value is outside the finite float backing domain"),
            );
        }

        // A typed numeric constant must satisfy the same exact step grid as
        // an init. Resolve the step in the type's defining package, while the
        // value above resolves in this constant's own package.
        if !nominal_reported
            && let (Some(LitKind::Number { value }), Some(target)) = (&value_kind, &target_type)
        {
            let parts = self.payload_scalar_parts(target);
            if !out_of_bounds(value, parts.min.as_ref(), parts.max.as_ref())
                && let Some(step) = parts
                    .constraint
                    .as_ref()
                    .and_then(|constraint| constraint.step.as_deref())
                    .and_then(ExactValue::parse)
                && exact_is_positive(&step)
            {
                let origin = parts
                    .min
                    .unwrap_or_else(|| ExactValue::parse("0").expect("zero parses"));
                if !((&value.0 - &origin.0) / &step.0).is_integer() {
                    self.error(DiagCode::TYPL_108, value_range, format!("const `{name}` value {} is off `{}`'s declared step grid (origin {}, step {})", value.to_decimal_string(), self.canonical_ref(target), origin.to_decimal_string(), step.to_decimal_string()));
                }
            }
        }

        let (value, regex) = match value_kind {
            Some(LitKind::Number { value }) => (value.to_decimal_string(), None),
            Some(LitKind::Bool(flag)) => (flag.to_string(), None),
            Some(LitKind::Str(text)) => (text, None),
            Some(LitKind::Regex(text)) => (String::new(), Some(text)),
            Some(LitKind::Reference(_)) | Some(LitKind::Malformed) | None => (
                value_literal
                    .as_ref()
                    .map(|literal| significant_text(literal.syntax()))
                    .unwrap_or_default(),
                None,
            ),
        };
        v2::ConstDef {
            type_ref,
            value,
            regex,
        }
    }

    /// The exact numeric bounds of a named scalar type, read at its
    /// definition site; constant bounds resolve in the defining package's
    /// context.
    fn named_scalar_bounds(
        &self,
        symbol: &Symbol,
    ) -> Option<(Option<ExactValue>, Option<ExactValue>)> {
        let Definition::Type(decl) = self.find_definition(symbol)? else {
            return None;
        };
        let constraint = decl.constraint()?;
        let package = self.package_handle(&symbol.package)?;
        let min = constraint
            .min()
            .and_then(|literal| self.numeric_literal_in(package, &literal));
        let max = constraint
            .max()
            .and_then(|literal| self.numeric_literal_in(package, &literal));
        Some((min, max))
    }

    /// The nominal violation for `const target = source_name`, if any: the
    /// display names of the two named types when `source_name` is a constant of
    /// a named type distinct from `target`'s (§5.7, TYPL-108). `None` when the
    /// source is not a constant, is not named-typed, or shares `target`'s type.
    fn nominal_init_violation(
        &self,
        target: &Symbol,
        source_name: &str,
    ) -> Option<(String, String)> {
        let source = self.resolution.symbols.get(source_name)?;
        if source.kind != SymbolKind::Const {
            return None;
        }
        let source_type = self.const_named_type(source)?;
        if (source_type.package.as_str(), source_type.name.as_str())
            == (target.package.as_str(), target.name.as_str())
        {
            return None;
        }
        Some((self.canonical_ref(target), self.canonical_ref(&source_type)))
    }

    /// The named type of a constant's value, resolved in the constant's own
    /// defining package: the type it declares (`const X : T`), or, for a
    /// constant with no declared type whose value names another constant, that
    /// constant's (expr-core §5.1). `None` for a primitive-typed constant, a
    /// constant that holds a literal and declares no type, a type that does not
    /// resolve, and a reference cycle.
    fn const_named_type(&self, symbol: &Symbol) -> Option<Symbol> {
        let mut symbol = symbol.clone();
        let mut visited = HashSet::new();
        loop {
            if symbol.kind != SymbolKind::Const
                || !visited.insert((symbol.package.clone(), symbol.name.clone()))
            {
                return None;
            }
            let Definition::Const(decl) = self.find_definition(&symbol)? else {
                return None;
            };
            let package = self.package_handle(&symbol.package)?;
            let resolution = resolve_package(self.db, self.ws, package, self.std);
            if let Some(path) = decl.type_ref() {
                if primitive_path_keyword(&path).is_some() {
                    return None;
                }
                return self.lookup_path_in(&resolution, &path).filter(|named| {
                    matches!(
                        named.kind,
                        SymbolKind::Type
                            | SymbolKind::Enum
                            | SymbolKind::EnumSet
                            | SymbolKind::Struct
                            | SymbolKind::Union
                    )
                });
            }
            let LitKind::Reference(reference) = literal_kind(&decl.value()?) else {
                return None;
            };
            symbol = resolution.symbols.get(&reference.name)?.clone();
        }
    }

    /// Validate a typl I-Regexp, then compile the Rust output's engine text.
    /// TYPL-106 reports syntax and portability refusals, nesting beyond 250
    /// groups, and reversed quantifier bounds compared as exact integers.
    /// TYPL-220 reports an accepted pattern the Rust compiler refuses.
    /// Inline clauses are checked at their literal; constants at their declaration.
    fn validate_regex(&mut self, raw: &str, range: TextRange) {
        if let Err(refusal) = crate::pattern::check(&ridl_ir::pattern::pattern_text(raw)) {
            self.error(DiagCode::TYPL_106, range, refusal.message);
        } else if let Some(reason) = regex_crate_verdict(&ridl_ir::pattern::rust_engine_text(
            &ridl_ir::pattern::normalised_pattern(raw),
        )) {
            self.error(
                DiagCode::TYPL_220,
                range,
                format!("the Rust `regex` crate cannot compile this pattern: {reason} (typl §2.7)"),
            );
        }
    }

    // --- scalar constraints -----------------------------------------------

    fn lower_scalar(
        &mut self,
        class: BackingClass,
        constraint: Option<ast::Constraint>,
        decl_span: TextRange,
    ) -> ScalarParts {
        match class {
            // §4.1: boolean has no constraint syntax; §16 defines no code for
            // a stray one, so it is ignored here.
            BackingClass::Boolean | BackingClass::Unknown => ScalarParts::empty(),
            BackingClass::Integer => self.lower_integer_scalar(constraint, decl_span),
            BackingClass::Float => self.lower_float_scalar(constraint, decl_span),
            BackingClass::Str => self.lower_len_scalar("string", true, constraint, decl_span),
            BackingClass::Bytes => self.lower_len_scalar("bytes", false, constraint, decl_span),
        }
    }

    fn lower_integer_scalar(
        &mut self,
        constraint: Option<ast::Constraint>,
        decl_span: TextRange,
    ) -> ScalarParts {
        let Some(constraint) = constraint else {
            self.warning(
                DiagCode::TYPL_101,
                decl_span,
                "`integer` without a range constraint".to_string(),
            );
            return ScalarParts {
                constraint: None,
                // §4.2 last row: no range derives int64.
                width: Some(v2::type_def::Width::IntWidth(v2::IntWidth::I64 as i32)),
                min: None,
                max: None,
            };
        };
        let min_literal = constraint.min();
        let max_literal = constraint.max();
        let min = min_literal
            .as_ref()
            .and_then(|literal| self.resolve_range_bound(literal));
        let max = max_literal
            .as_ref()
            .and_then(|literal| self.resolve_range_bound(literal));
        // A bound that is written but does not resolve numerically (an unknown,
        // cyclic, or non-numeric constant reference) is not an omitted bound:
        // taking the §5.5 default would derive a definite width that flips when
        // the constant later resolves — a silent wire break. The width defers
        // instead (the TYPL-111 shape); `resolve_range_bound` has already
        // reported the unresolved constant.
        let unresolved_bound =
            (min_literal.is_some() && min.is_none()) || (max_literal.is_some() && max.is_none());

        // TYPL-105: `step` quantizes floats only (§4.3).
        if let Some(step) = constraint.step() {
            self.error(
                DiagCode::TYPL_105,
                step.syntax().text_range(),
                "`step` is not valid on an `integer` type".to_string(),
            );
        }
        if let (Some(min), Some(max)) = (&min, &max)
            && validate_range(min, max).is_some()
        {
            self.error(
                DiagCode::TYPL_104,
                constraint.syntax().text_range(),
                format!(
                    "range minimum {} is greater than maximum {}",
                    min.to_decimal_string(),
                    max.to_decimal_string()
                ),
            );
        }

        // §5.5: a bound genuinely omitted from source defaults to the widest
        // value the inferred width allows — the int64 domain edge on the
        // open side.
        let width = if unresolved_bound {
            None
        } else {
            let effective_min = min.clone().unwrap_or_else(|| int64_edge(false));
            let effective_max = max.clone().unwrap_or_else(|| int64_edge(true));
            match derive_int_width(&IntRange {
                min: effective_min,
                max: effective_max,
            }) {
                Ok(width) => Some(v2::type_def::Width::IntWidth(
                    v2::IntWidth::from(width) as i32
                )),
                Err(error) => {
                    debug_assert_eq!(error.code(), "TYPL-111");
                    self.error(
                        DiagCode::TYPL_111,
                        constraint.syntax().text_range(),
                        "integer range bound outside the `int64` domain `[-2^63..2^63-1]`"
                            .to_string(),
                    );
                    None
                }
            }
        };
        ScalarParts {
            constraint: Some(v2::Constraint {
                min: min.as_ref().map(ExactValue::to_decimal_string),
                max: max.as_ref().map(ExactValue::to_decimal_string),
                step: None,
                len_min: None,
                len_max: None,
                ..Default::default()
            }),
            width,
            min,
            max,
        }
    }

    fn lower_float_scalar(
        &mut self,
        constraint: Option<ast::Constraint>,
        decl_span: TextRange,
    ) -> ScalarParts {
        let missing_constraint_warning = |checker: &mut Self, span| {
            checker.warning(
                DiagCode::TYPL_102,
                span,
                "`float` without both a range and a `step`".to_string(),
            );
        };
        let Some(constraint) = constraint else {
            missing_constraint_warning(self, decl_span);
            return ScalarParts {
                constraint: None,
                width: Some(v2::type_def::Width::FloatWidth(v2::FloatWidth::F64 as i32)),
                min: None,
                max: None,
            };
        };
        let min_literal = constraint.min();
        let max_literal = constraint.max();
        let min = min_literal
            .as_ref()
            .and_then(|literal| self.resolve_range_bound(literal));
        let max = max_literal
            .as_ref()
            .and_then(|literal| self.resolve_range_bound(literal));

        let step_literal = constraint.step();
        let step = step_literal
            .as_ref()
            .and_then(|literal| self.resolve_range_bound(literal));
        // Same rule as the integer path: a written-but-unresolved bound or
        // step must not silently derive a definite width — defer it. The
        // unresolved constant has already been reported by
        // `resolve_range_bound`.
        let unresolved_bound = (min_literal.is_some() && min.is_none())
            || (max_literal.is_some() && max.is_none())
            || (step_literal.is_some() && step.is_none());
        // The T10 review fact: `1` and `1.0` erase to one ExactValue, so the
        // integer-form check reads the raw CST token kind.
        if let Some(literal) = &step_literal
            && literal.int_number_token().is_some()
        {
            self.error(
                DiagCode::TYPL_105,
                literal.syntax().text_range(),
                "integer-form `step` on a `float` type (write `1.0`, not `1`)".to_string(),
            );
        }

        if let (Some(min), Some(max)) = (&min, &max)
            && validate_range(min, max).is_some()
        {
            self.error(
                DiagCode::TYPL_104,
                constraint.syntax().text_range(),
                format!(
                    "range minimum {} is greater than maximum {}",
                    min.to_decimal_string(),
                    max.to_decimal_string()
                ),
            );
        }

        let float_range = |step: Option<ExactValue>| FloatRange {
            min: min
                .clone()
                .unwrap_or_else(|| ExactValue::parse("0").expect("0 parses")),
            max: max
                .clone()
                .unwrap_or_else(|| ExactValue::parse("0").expect("0 parses")),
            step,
        };
        if let (Some(_), Some(_), Some(step_value)) = (&min, &max, &step) {
            if let Some(kind) = validate_step(&float_range(Some(step_value.clone()))) {
                debug_assert_eq!(kind.code(), "TYPL-105");
                let message = match kind {
                    DiagKind::StepNonPositive => "`step` must be positive",
                    DiagKind::StepLargerThanRange => "`step` is larger than the range",
                    _ => "`step` does not fit the range",
                };
                self.error(
                    DiagCode::TYPL_105,
                    step_literal
                        .as_ref()
                        .map(|literal| literal.syntax().text_range())
                        .unwrap_or_else(|| constraint.syntax().text_range()),
                    message.to_string(),
                );
            }
        } else if let Some(step_value) = &step
            && !exact_is_positive(step_value)
        {
            self.error(
                DiagCode::TYPL_105,
                step_literal
                    .as_ref()
                    .map(|literal| literal.syntax().text_range())
                    .unwrap_or_else(|| constraint.syntax().text_range()),
                "`step` must be positive".to_string(),
            );
        }

        // §4 recommendation: a float wants both a range and a step. Judged on
        // the written literals — a bound that is written but unresolved is
        // declared, not missing.
        if min_literal.is_none() || max_literal.is_none() || step_literal.is_none() {
            missing_constraint_warning(self, decl_span);
        }

        let width = if unresolved_bound {
            None
        } else {
            let width = if min.is_some() && max.is_some() {
                derive_float_width(&float_range(step.clone()))
            } else {
                crate::scalar::FloatWidth::F64
            };
            Some(v2::type_def::Width::FloatWidth(
                v2::FloatWidth::from(width) as i32
            ))
        };
        ScalarParts {
            constraint: Some(v2::Constraint {
                min: min.as_ref().map(ExactValue::to_decimal_string),
                max: max.as_ref().map(ExactValue::to_decimal_string),
                step: step.as_ref().map(ExactValue::to_decimal_string),
                len_min: None,
                len_max: None,
                ..Default::default()
            }),
            width,
            min,
            max,
        }
    }

    #[allow(deprecated)]
    fn lower_len_scalar(
        &mut self,
        noun: &str,
        allow_pattern: bool,
        constraint: Option<ast::Constraint>,
        decl_span: TextRange,
    ) -> ScalarParts {
        // TYPL-105: `step` quantizes floats only (§4.3).
        if let Some(step) = constraint.as_ref().and_then(ast::Constraint::step) {
            self.error(
                DiagCode::TYPL_105,
                step.syntax().text_range(),
                format!("`step` is not valid on a `{noun}` length"),
            );
        }
        let len_bound = constraint.as_ref().and_then(LengthLimits::of_constraint);
        if let Some(bound) = &len_bound {
            // §4.4–§4.5: the maximum of `[n..]` is the default one.
            self.check_length_bound(bound, Some(256));
        }
        let (len_min, len_max) = match &len_bound {
            Some(bound) => {
                let min = bound
                    .min
                    .as_ref()
                    .and_then(|literal| self.numeric_literal(literal))
                    .and_then(|value| exact_to_u64(&value));
                let max = bound
                    .max
                    .as_ref()
                    .and_then(|literal| self.numeric_literal(literal))
                    .and_then(|value| exact_to_u64(&value));
                let (len_min, len_max) = if bound.range {
                    (min.unwrap_or(0), max.unwrap_or(256))
                } else {
                    // A single length is a fixed bound: `[N]` (§5.3–§5.4).
                    let n = min.unwrap_or(0);
                    (n, n)
                };
                // TYPL-116 (ADR-0030 decision 7): an upper limit above the
                // advised bound.
                let (limit, unit) = if noun == "string" {
                    (STRING_BOUND_MAX_CHARS, "characters")
                } else {
                    (BYTES_BOUND_MAX, "bytes")
                };
                if len_max > limit {
                    self.warning(
                        DiagCode::TYPL_116,
                        bound.span,
                        format!(
                            "the `{noun}` bound {len_max} is above the advised limit of {limit} \
                             {unit}; the largest payload of any kind is {PAYLOAD_CEILING} bytes"
                        ),
                    );
                }
                (len_min, len_max)
            }
            None => {
                // §4.4–§4.5: the `[0..256]` default applies, with a warning.
                self.warning(
                    DiagCode::TYPL_103,
                    decl_span,
                    format!("`{noun}` without explicit bounds; the default `[0..256]` applies"),
                );
                (0, 256)
            }
        };

        let mut matches = Vec::new();
        if !allow_pattern {
            // §5.4: bytes take no `matches`; the clause would be dropped.
            for match_literal in constraint.iter().flat_map(ast::Constraint::match_patterns) {
                self.error(
                    DiagCode::TYPL_226,
                    match_literal.syntax().text_range(),
                    format!("`{noun}` takes no `matches` clause; it is opaque"),
                );
            }
        }
        if allow_pattern {
            for match_literal in constraint.iter().flat_map(ast::Constraint::match_patterns) {
                let (pattern, pattern_const) = match literal_kind(&match_literal) {
                    LitKind::Regex(text) => {
                        // TYPL-106: validate each inline regex here. Named regex
                        // constants are validated at their own declarations.
                        self.validate_regex(&text, match_literal.syntax().text_range());
                        (Some(text), None)
                    }
                    LitKind::Reference(reference) => match self.const_regex_value(&reference) {
                        Some((text, canonical)) => (Some(text), Some(canonical)),
                        // Keep the name of an unresolved or non-regex constant,
                        // and report it: no pattern would be checked. A name
                        // that ends the constraint with no closing `]` (as in
                        // `matches lib.R`, where the parser stops at `.`) already
                        // drew a parse error, so it is not reported again.
                        None => {
                            let name = significant_text(match_literal.syntax());
                            let unclosed = match_literal.syntax().next_sibling_or_token().is_none();
                            if !unclosed {
                                self.error(
                                    DiagCode::TYPL_226,
                                    match_literal.syntax().text_range(),
                                    format!(
                                        "`matches {name}` does not name a regex constant; \
                                         no pattern would be checked"
                                    ),
                                );
                            }
                            (None, Some(name))
                        }
                    },
                    _ => continue,
                };
                matches.push(v2::Match {
                    pattern,
                    pattern_const,
                });
            }
        }
        let (pattern, pattern_const) = matches
            .first()
            .map(|clause| {
                (
                    clause
                        .pattern
                        .as_deref()
                        .map(ridl_ir::pattern::deprecated_ir_literal),
                    clause.pattern_const.clone(),
                )
            })
            .unwrap_or_default();
        ScalarParts {
            constraint: Some(v2::Constraint {
                min: None,
                max: None,
                step: None,
                len_min: Some(len_min),
                len_max: Some(len_max),
                pattern,
                pattern_const,
                matches,
            }),
            width: None,
            min: None,
            max: None,
        }
    }

    /// Lowers a declared `= value` init, validating it against the scalar
    /// bounds (TYPL-109): a numeric init against the numeric range, a
    /// string/bytes init against the length bound and, where the type carries a
    /// `matches` pattern, against that pattern (see [`Checker::check_string_init`]).
    /// Returns `(declared_init, init)`; both stay absent when no init is
    /// declared — derivation happens in a separate pass.
    /// `violation` is the code an out-of-constraint init draws: TYPL-109 at
    /// the vocabulary layer (types and fields), RIDL-110 for a signal's
    /// `= value` override (ridl §4.4) — one validation, two codes.
    /// `named` is the named type the init belongs to, when there is one: a
    /// reference to a constant of another named type draws `violation`
    /// (typl §5.7) and lowers no declared init and no value.
    fn lower_declared_init(
        &mut self,
        init: Option<ast::InitValue>,
        parts: &ScalarParts,
        target: &InitTarget,
        named: Option<&Symbol>,
        violation: DiagCode,
    ) -> (Option<String>, Option<v2::InitValue>) {
        let Some(literal) = init.as_ref().and_then(ast::InitValue::literal) else {
            return (None, None);
        };
        let value = match literal_kind(&literal) {
            LitKind::Number { value } => Some(ConstValue::Number(value)),
            LitKind::Bool(flag) => Some(ConstValue::Bool(flag)),
            LitKind::Str(text) => Some(ConstValue::Text(text)),
            LitKind::Regex(text) => Some(ConstValue::Regex(text)),
            LitKind::Reference(reference) => {
                let name = &reference.name;
                if let Some(named) = named
                    && let Some((target_display, source_display)) =
                        self.nominal_init_violation(named, name)
                {
                    self.error(
                        violation,
                        literal.syntax().text_range(),
                        format!(
                            "init reference `{name}` of type `{source_display}` cannot initialize a value of type `{target_display}` — nominal types are not interchangeable (§5.7)",
                        ),
                    );
                    // No init is lowered. The value stays derivable, so that
                    // no TYPL-115 follows for a declared init.
                    return (
                        None,
                        Some(v2::InitValue {
                            derivable: true,
                            value: None,
                        }),
                    );
                }
                let value = self.const_value_in(self.pkg, &reference).ok();
                if value.is_none() {
                    self.error(
                        violation,
                        literal.syntax().text_range(),
                        format!("init reference `{name}` does not resolve to a constant value"),
                    );
                }
                value
            }
            LitKind::Malformed => None,
        };
        let range = literal.syntax().text_range();
        let valid_kind = match (target, value.as_ref()) {
            (InitTarget::Scalar(BackingClass::Integer), Some(ConstValue::Number(value))) => {
                value.0.is_integer()
            }
            (InitTarget::Scalar(BackingClass::Float), Some(ConstValue::Number(_)))
            | (InitTarget::Scalar(BackingClass::Boolean), Some(ConstValue::Bool(_)))
            | (
                InitTarget::Scalar(BackingClass::Str | BackingClass::Bytes),
                Some(ConstValue::Text(_)),
            ) => true,
            (InitTarget::Enum(values), Some(ConstValue::Number(value))) => values.contains(value),
            (InitTarget::Composite, _) => false,
            (InitTarget::Unknown | InitTarget::Scalar(BackingClass::Unknown), _) | (_, None) => {
                true
            }
            _ => false,
        };
        if !valid_kind {
            let message = match target {
                InitTarget::Enum(_) => "init value must be one of the enum's declared integer values".to_string(),
                InitTarget::Composite => "this composite type has no literal init syntax; omit the override to derive its init".to_string(),
                InitTarget::Scalar(class) => format!("init value does not have the declared type's {} value kind", primitive_noun(*class)),
                InitTarget::Unknown => unreachable!(),
            };
            self.error(violation, range, message);
        }
        let text = match value {
            Some(ConstValue::Number(value)) => {
                if valid_kind
                    && matches!(target, InitTarget::Scalar(BackingClass::Float))
                    && !init::float_in_finite_domain(&value)
                {
                    self.error(
                        violation,
                        range,
                        "init value is outside the finite float backing domain".to_string(),
                    );
                } else if valid_kind
                    && out_of_bounds(&value, parts.min.as_ref(), parts.max.as_ref())
                {
                    self.error(
                        violation,
                        range,
                        format!(
                            "init value {} is outside the declared range [{}..{}]",
                            value.to_decimal_string(),
                            render_bound(parts.min.as_ref()),
                            render_bound(parts.max.as_ref()),
                        ),
                    );
                } else if valid_kind
                    && matches!(target, InitTarget::Scalar(BackingClass::Integer))
                    && outside_int64(&value)
                {
                    // An open range side does not widen the domain (§4.2).
                    self.error(
                        violation,
                        range,
                        format!(
                            "init value {} is outside the `int64` domain `[-2^63..2^63-1]`",
                            value.to_decimal_string()
                        ),
                    );
                } else if valid_kind
                    && let Some(step) = parts
                        .constraint
                        .as_ref()
                        .and_then(|c| c.step.as_deref())
                        .and_then(ExactValue::parse)
                    && step > ExactValue::parse("0").expect("zero is a numeric literal")
                {
                    let origin = parts.min.clone().unwrap_or_else(|| {
                        ExactValue::parse("0").expect("zero is a numeric literal")
                    });
                    if !((&value.0 - &origin.0) / &step.0).is_integer() {
                        self.error(
                            violation,
                            range,
                            format!(
                                "init value {} is off the declared step grid (origin {}, step {})",
                                value.to_decimal_string(),
                                origin.to_decimal_string(),
                                step.to_decimal_string()
                            ),
                        );
                    }
                }
                value.to_decimal_string()
            }
            Some(ConstValue::Bool(flag)) => flag.to_string(),
            Some(ConstValue::Text(text)) => {
                if valid_kind {
                    self.check_string_init(
                        &text,
                        parts,
                        matches!(target, InitTarget::Scalar(BackingClass::Bytes)),
                        range,
                        violation,
                        "init",
                    );
                }
                text
            }
            Some(ConstValue::Regex(text)) => text,
            None => significant_text(literal.syntax()),
        };
        (
            Some(text.clone()),
            Some(v2::InitValue {
                derivable: true,
                value: Some(text),
            }),
        )
    }

    /// Checks a declared string/bytes init or constant value against the type's length bound and,
    /// where a `matches` pattern is present, against that pattern (TYPL-109,
    /// §5.8). String length counts Unicode scalar values; bytes length counts
    /// UTF-8 bytes. Both are counted on the value of the literal, after its
    /// escapes are replaced (§2.6).
    /// Every clause must match the whole value, using the normalised pattern
    /// and the Rust output's engine text. A pattern the Rust compiler refuses
    /// is skipped here; validation reports it at its own site. Reached
    /// with a populated `constraint` for a named `type` and, for a
    /// struct field too: the length bound and `matches` pattern flow into the
    /// field's `ScalarParts` whether the field is an inline string/bytes scalar
    /// or is typed by a named string/bytes `type` (see [`Checker::lower_field`]).
    /// `violation` is the emitted code — see [`Checker::lower_declared_init`].
    /// `subject` opens each message: `init`, or the constant whose value is
    /// checked.
    fn check_string_init(
        &mut self,
        text: &str,
        parts: &ScalarParts,
        bytes: bool,
        range: TextRange,
        violation: DiagCode,
        subject: &str,
    ) {
        let Some(constraint) = &parts.constraint else {
            return;
        };
        let length = if bytes {
            text.len()
        } else {
            text.chars().count()
        } as u64;
        if let Some(min) = constraint.len_min
            && length < min
        {
            self.error(
                violation,
                range,
                format!("{subject} string length {length} is below the declared minimum {min}"),
            );
        } else if let Some(max) = constraint.len_max
            && length > max
        {
            self.error(
                violation,
                range,
                format!("{subject} string length {length} exceeds the declared maximum {max}"),
            );
        }
        for clause in ridl_ir::pattern::ir_match_clauses(constraint).clauses {
            if let Some(pattern) = clause.pattern
                && let Ok(regex) = regex::Regex::new(&ridl_ir::pattern::rust_engine_text(
                    &ridl_ir::pattern::normalised_pattern(pattern),
                ))
                && !regex.is_match(text)
            {
                let clause_text = clause.pattern_const.unwrap_or(pattern);
                self.error(
                    violation,
                    range,
                    format!(
                        "{subject} string `{}` does not match the type's `matches` pattern {}",
                        ridl_ir::escape_value(text),
                        ridl_ir::escape_controls(clause_text),
                    ),
                );
            }
        }
    }

    // --- structs ----------------------------------------------------------

    fn lower_struct(&mut self, decl: &ast::StructDef) -> v2::StructDef {
        // Pre-pass: the reserved tombstones, for TYPL-210/211.
        let mut reserved_names: HashSet<String> = HashSet::new();
        let mut reserved_values: HashSet<i64> = HashSet::new();
        for member in decl.members() {
            if let ast::StructMember::Reserved(entry) = member {
                self.record_reserved(&entry, &mut reserved_names, &mut reserved_values);
            }
        }

        // TYPL-215: a field name declared twice, exactly (issue #244). Keyed
        // on the raw source name, and checked before RIDL-149's projection
        // map so an exact duplicate never reaches it — an exact duplicate
        // collides trivially under any name transform, and RIDL-149's message
        // describes a transform that did nothing.
        let mut declared: HashMap<String, TextRange> = HashMap::new();

        // RIDL-149: two field names that collide after the pinned name
        // transform (ADR-0016 decisions 3 and 4). Struct fields joined this
        // check when the proto3 backend started projecting them onto proto3, whose field
        // namespace is snake_case. Keyed on the projection, holding the first
        // field's source name and span for the label.
        let mut projected: HashMap<String, (String, TextRange)> = HashMap::new();

        let mut members = Vec::new();
        let mut ordinal = 0u32;
        let mut fixed = true;
        for member in decl.members() {
            ordinal += 1;
            match member {
                ast::StructMember::Reserved(entry) => {
                    // A tombstone implies evolution; an evolved struct is
                    // never emitted as a fixed inline layout.
                    fixed = false;
                    self.reserved_doc_links(&entry);
                    members.push(v2::StructMember {
                        member: Some(v2::struct_member::Member::Reserved(lower_reserved(
                            &entry, ordinal,
                        ))),
                    });
                }
                ast::StructMember::Field(field) => {
                    if let Some(name) = member_name(field.name())
                        && reserved_names.contains(&name)
                    {
                        self.error(
                            DiagCode::TYPL_210,
                            member_name_range(field.name(), field.syntax()),
                            format!("field `{name}` re-declares a `reserved` name"),
                        );
                    }
                    if let Some(name) = member_name(field.name()) {
                        let range = member_name_range(field.name(), field.syntax());
                        if let Some(first) = declared.get(&name).copied() {
                            self.duplicate_field(&name, range, first, FieldContainer::Struct);
                        } else {
                            declared.insert(name.clone(), range);
                            let projection = snake_case(&name);
                            if let Some((first_name, first)) = projected.get(&projection).cloned() {
                                self.colliding_projected_name(
                                    &name,
                                    &first_name,
                                    &Collision::Snake(projection),
                                    range,
                                    first,
                                );
                            } else {
                                projected.insert(projection, (name, range));
                            }
                        }
                    }
                    let lowered = self.lower_field(&field, ordinal);
                    if lowered
                        .r#type
                        .as_ref()
                        .is_none_or(|ty| ty.optional || !self.lowered_source_is_fixed(&field))
                    {
                        fixed = false;
                    }
                    members.push(v2::StructMember {
                        member: Some(v2::struct_member::Member::Field(Box::new(lowered))),
                    });
                }
            }
        }
        v2::StructDef {
            members,
            fixed_layout: fixed && ordinal > 0,
        }
    }

    /// Whether a field's declared type is fixed-width, judged from the source
    /// in the checked package's context.
    fn lowered_source_is_fixed(&self, field: &ast::FieldDef) -> bool {
        let Some(field_type) = field.field_type() else {
            return false;
        };
        let mut visiting = HashSet::new();
        self.field_type_is_fixed(&self.resolution, &field_type, &mut visiting)
    }

    fn lower_field(&mut self, field: &ast::FieldDef, ordinal: u32) -> v2::Field {
        let name = member_name(field.name()).unwrap_or_default();
        let lowered = field
            .field_type()
            .map(|field_type| self.lower_field_type(&field_type, false));
        // The field's own bounds validate a declared init (TYPL-109): the exact
        // numeric bounds for a numeric field, and the length bounds plus `matches`
        // pattern for a string/bytes field — inline or through a named string
        // `type`. Both come from the lowered field type.
        let bounds_parts = ScalarParts {
            constraint: lowered.as_ref().and_then(|l| l.init_constraint.clone()),
            width: None,
            min: lowered
                .as_ref()
                .and_then(|l| l.scalar_bounds.as_ref())
                .and_then(|(min, _)| min.clone()),
            max: lowered
                .as_ref()
                .and_then(|l| l.scalar_bounds.as_ref())
                .and_then(|(_, max)| max.clone()),
        };
        let target = lowered
            .as_ref()
            .map(|l| self.field_init_target(&l.ty))
            .unwrap_or(InitTarget::Unknown);
        let named = lowered.as_ref().and_then(|l| match l.ty.kind.as_ref() {
            Some(v2::field_type::Kind::Named(name)) => self.resolve_canonical(name),
            _ => None,
        });
        let (declared_init, declared) = self.lower_declared_init(
            field.init_value(),
            &bounds_parts,
            &target,
            named.as_ref(),
            DiagCode::TYPL_109,
        );
        // A field without a declared init derives one from the §5.8 table
        // (a named reference resolves to the referenced type's own init).
        let init = match declared {
            Some(init) => Some(init),
            None => lowered.as_ref().map(|l| self.derive_field_init(&l.ty)),
        };
        // The field's own doc envelope (typl §14, ADR-0026): the IR carries
        // `labels` and `deprecated` on a field, so the tags fill them as on a
        // declaration.
        let doc_info = docs::scan(&field.doc_comments());
        let (links, see) = self.doc_links(&doc_info);
        self.deprecated_without_reason(
            &doc_info,
            &name,
            member_name_range(field.name(), field.syntax()),
        );
        v2::Field {
            name,
            ordinal,
            r#type: lowered.map(|l| l.ty),
            declared_init,
            init,
            doc: doc_info.doc,
            labels: doc_info.labels,
            deprecated: doc_info.deprecated,
            links,
            see,
            since: doc_info.since,
        }
    }

    /// Derives a field's init from its lowered field type (typl §5.8), resolving
    /// a named reference to the referenced type's own init. See [`crate::init`].
    fn derive_field_init(&self, field_type: &v2::FieldType) -> v2::InitValue {
        init::derive_field_init(field_type, &|name| self.named_ref_init(name))
    }

    /// The derived init of a named reference (`Speed`, `ridl.std.Name`), by kind
    /// (typl §5.8): a scalar `type` materializes its value; an `enum` its `0`
    /// or lowest value; an `enumset` the empty set; a `struct` or `union` is a
    /// composite the consumer reconstructs, with derivability inherited from
    /// its fields or first arm respectively. An unresolved reference — already reported by
    /// the type-resolution pass — is treated as a derivable composite.
    fn named_ref_init(&self, canonical: &str) -> v2::InitValue {
        match self.resolve_canonical(canonical) {
            Some(symbol) => self.named_type_init(&symbol),
            None => v2::InitValue {
                derivable: true,
                value: None,
            },
        }
    }

    /// The derived init of a resolved named type (typl §5.8).
    fn named_type_init(&self, symbol: &Symbol) -> v2::InitValue {
        match symbol.kind {
            SymbolKind::Type => {
                let Some(Definition::Type(decl)) = self.find_definition(symbol) else {
                    return v2::InitValue {
                        derivable: true,
                        value: None,
                    };
                };
                // A named type with its own declared init carries that value.
                if let Some(init) = self.declared_type_init(&decl, symbol) {
                    return init;
                }
                match backing_class(decl.backing()) {
                    BackingClass::Boolean => v2::InitValue {
                        derivable: true,
                        value: Some("false".to_string()),
                    },
                    BackingClass::Integer | BackingClass::Float => {
                        let (min, max) = self.named_scalar_bounds(symbol).unwrap_or((None, None));
                        let init = init::numeric_zero_or_min(
                            min,
                            max,
                            self.named_init_constraint(symbol)
                                .and_then(|c| c.step.as_deref().and_then(ExactValue::parse)),
                        );
                        if backing_class(decl.backing()) == BackingClass::Float {
                            init::finite_float_init(init)
                        } else {
                            init
                        }
                    }
                    BackingClass::Str | BackingClass::Bytes => {
                        init::string_init(self.named_string_constraint(symbol).as_ref())
                    }
                    BackingClass::Unknown => v2::InitValue {
                        derivable: true,
                        value: None,
                    },
                }
            }
            SymbolKind::Enum => self.enum_default_init(symbol),
            SymbolKind::EnumSet => v2::InitValue {
                // The empty set — no bits set (typl §5.8).
                derivable: true,
                value: Some(String::new()),
            },
            SymbolKind::Struct | SymbolKind::Union => v2::InitValue {
                derivable: self.composite_is_derivable(symbol),
                value: None,
            },
            SymbolKind::Const => v2::InitValue {
                derivable: false,
                value: None,
            },
            // Unreachable through `resolve_type_path`, which rejects an
            // interface in type position; kept derivable as the safe default.
            SymbolKind::Interface | SymbolKind::Service => v2::InitValue {
                derivable: true,
                value: None,
            },
        }
    }

    /// The materialized value of a named type's own declared `= value` init
    /// (typl §5.8), or `None` when the type declares no init. A constant-valued
    /// init resolves through the const chain in the type's defining package.
    fn declared_type_init(&self, decl: &ast::TypeDef, symbol: &Symbol) -> Option<v2::InitValue> {
        let literal = decl.init_value()?.literal()?;
        let value = match literal_kind(&literal) {
            LitKind::Number { value } => value.to_decimal_string(),
            LitKind::Bool(flag) => flag.to_string(),
            LitKind::Str(text) => text,
            LitKind::Reference(reference) => {
                let package = self.package_handle(&symbol.package)?;
                match self.const_value_in(package, &reference).ok()? {
                    ConstValue::Number(value) => value.to_decimal_string(),
                    ConstValue::Bool(flag) => flag.to_string(),
                    ConstValue::Text(text) => text,
                    ConstValue::Regex(_) => return None,
                }
            }
            LitKind::Regex(_) | LitKind::Malformed => return None,
        };
        Some(v2::InitValue {
            derivable: true,
            value: Some(value),
        })
    }

    /// The derived enum init (typl §5.8): the value `0` when an enum value
    /// declares it, otherwise the lowest declared value. A degenerate enum with
    /// no integer-valued members is not derivable.
    fn enum_default_init(&self, symbol: &Symbol) -> v2::InitValue {
        let Some(Definition::Enum(decl)) = self.find_definition(symbol) else {
            return v2::InitValue {
                derivable: true,
                value: None,
            };
        };
        let values: Vec<i64> = decl
            .values()
            .filter_map(
                |value| match value.value().map(|literal| literal_kind(&literal)) {
                    Some(LitKind::Number { value }) => exact_to_i64(&value),
                    _ => None,
                },
            )
            .collect();
        match values.iter().copied().min() {
            Some(_) if values.contains(&0) => v2::InitValue {
                derivable: true,
                value: Some("0".to_string()),
            },
            Some(lowest) => v2::InitValue {
                derivable: true,
                value: Some(lowest.to_string()),
            },
            None => v2::InitValue {
                derivable: false,
                value: None,
            },
        }
    }

    /// Composite inits remain unmaterialized, but their derivability follows
    /// the struct's fields or the union's first arm (typl §5.8).
    fn composite_is_derivable(&self, symbol: &Symbol) -> bool {
        self.symbol_init_is_derivable(symbol, &mut HashSet::new(), &mut HashMap::new())
    }

    fn symbol_init_is_derivable(
        &self,
        symbol: &Symbol,
        visiting: &mut HashSet<(String, String)>,
        completed: &mut HashMap<(String, String), bool>,
    ) -> bool {
        if !matches!(symbol.kind, SymbolKind::Struct | SymbolKind::Union) {
            return self.named_type_init(symbol).derivable;
        }
        let key = (symbol.package.clone(), symbol.name.clone());
        // Shared descendants are checked once per derivation. Active paths
        // remain separate: their repeated occurrence is a recursion cycle.
        if let Some(derivable) = completed.get(&key) {
            return *derivable;
        }
        // Recursive composites are diagnosed separately as TYPL-206.
        if !visiting.insert(key.clone()) {
            return false;
        }
        let result = (|| {
            let Some(package) = self.package_handle(&symbol.package) else {
                return true;
            };
            let resolution = resolve_package(self.db, self.ws, package, self.std);
            match self.find_definition(symbol) {
                Some(Definition::Struct(decl)) => decl.members().all(|member| match member {
                    ast::StructMember::Reserved(_) => true,
                    ast::StructMember::Field(field) => {
                        // Explicit values have been validated by field lowering.
                        field.init_value().is_some()
                            || field.field_type().is_none_or(|ty| {
                                self.field_init_is_derivable(
                                    package,
                                    &resolution,
                                    &ty,
                                    visiting,
                                    completed,
                                )
                            })
                    }
                }),
                Some(Definition::Union(decl)) => {
                    let Some(first_arm) = decl.syntax().children().find_map(ast::UnionArm::cast)
                    else {
                        return false;
                    };
                    first_arm.type_ref().is_none_or(|path| {
                        self.lookup_path_in(&resolution, &path).is_none_or(|arm| {
                            self.symbol_init_is_derivable(&arm, visiting, completed)
                        })
                    })
                }
                _ => true,
            }
        })();
        visiting.remove(&key);
        completed.insert(key, result);
        result
    }

    fn field_init_is_derivable(
        &self,
        package: Package,
        resolution: &Resolution,
        ty: &ast::FieldType,
        visiting: &mut HashSet<(String, String)>,
        completed: &mut HashMap<(String, String), bool>,
    ) -> bool {
        let minimum = |bound: Option<ast::Bound>| {
            bound
                .and_then(|bound| bound.min())
                .and_then(|literal| self.numeric_literal_in(package, &literal))
                .and_then(|value| exact_to_u64(&value))
                .unwrap_or(0)
        };
        match ty {
            ast::FieldType::Optional(_) => true,
            ast::FieldType::Path(path) => self
                .lookup_path_in(resolution, path)
                .is_none_or(|symbol| self.symbol_init_is_derivable(&symbol, visiting, completed)),
            ast::FieldType::Primitive(node) => {
                let (_, class) = primitive_of(node);
                let constraint = node.constraint();
                match class {
                    BackingClass::Float => {
                        let bound = |literal: Option<ast::Literal>| {
                            literal.and_then(|literal| self.numeric_literal_in(package, &literal))
                        };
                        init::finite_float_init(init::numeric_zero_or_min(
                            bound(constraint.as_ref().and_then(ast::Constraint::min)),
                            bound(constraint.as_ref().and_then(ast::Constraint::max)),
                            bound(constraint.as_ref().and_then(ast::Constraint::step)),
                        ))
                        .derivable
                    }
                    BackingClass::Str | BackingClass::Bytes => {
                        let (min, _) = self.string_len_bounds(package, constraint.as_ref());
                        min == 0
                            && constraint.as_ref().is_none_or(|constraint| {
                                constraint.match_patterns().next().is_none()
                            })
                    }
                    _ => true,
                }
            }
            ast::FieldType::Tuple(tuple) => tuple.fields().all(|field| {
                field.field_type().is_none_or(|inner| {
                    self.field_init_is_derivable(package, resolution, &inner, visiting, completed)
                })
            }),
            ast::FieldType::Array(array) => {
                minimum(array.bound()) == 0
                    || array.element().is_none_or(|inner| {
                        self.field_init_is_derivable(
                            package, resolution, &inner, visiting, completed,
                        )
                    })
            }
            ast::FieldType::Map(map) => match minimum(map.bound()) {
                0 => true,
                1 => {
                    map.key().is_some_and(|key| {
                        self.field_init_is_derivable(package, resolution, &key, visiting, completed)
                    }) && map.value().is_some_and(|value| {
                        self.field_init_is_derivable(
                            package, resolution, &value, visiting, completed,
                        )
                    })
                }
                _ => false,
            },
        }
    }

    /// The length bounds and `matches` pattern of a named string/bytes `type`, as
    /// an IR constraint (read-only, no diagnostics), for init validation and
    /// derivation. `None` when the symbol is not a string/bytes type.
    #[allow(deprecated)]
    fn named_string_constraint(&self, symbol: &Symbol) -> Option<v2::Constraint> {
        let Definition::Type(decl) = self.find_definition(symbol)? else {
            return None;
        };
        match backing_class(decl.backing()) {
            BackingClass::Str | BackingClass::Bytes => {}
            _ => return None,
        }
        let package = self.package_handle(&symbol.package)?;
        let constraint = decl.constraint();
        let (len_min, len_max) = self.string_len_bounds(package, constraint.as_ref());
        let matches: Vec<_> = self
            .string_pattern(package, constraint.as_ref())
            .into_iter()
            .map(|(pattern, pattern_const)| v2::Match {
                pattern,
                pattern_const,
            })
            .collect();
        let (pattern, pattern_const) = matches
            .first()
            .map(|clause| {
                (
                    clause
                        .pattern
                        .as_deref()
                        .map(ridl_ir::pattern::deprecated_ir_literal),
                    clause.pattern_const.clone(),
                )
            })
            .unwrap_or_default();
        Some(v2::Constraint {
            min: None,
            max: None,
            step: None,
            len_min: Some(len_min),
            len_max: Some(len_max),
            pattern,
            pattern_const,
            matches,
        })
    }

    /// The length bounds of a string/bytes constraint, mirroring
    /// [`Checker::lower_len_scalar`] but read-only: the §4.4 default `[0..256]`
    /// when no length bound is written, a fixed `[N]` as `(N, N)`.
    fn string_len_bounds(
        &self,
        package: Package,
        constraint: Option<&ast::Constraint>,
    ) -> (u64, u64) {
        let Some(bound) = constraint.and_then(LengthLimits::of_constraint) else {
            return (0, 256);
        };
        let min = bound
            .min
            .and_then(|literal| self.numeric_literal_in(package, &literal))
            .and_then(|value| exact_to_u64(&value));
        if bound.range {
            let max = bound
                .max
                .and_then(|literal| self.numeric_literal_in(package, &literal))
                .and_then(|value| exact_to_u64(&value));
            (min.unwrap_or(0), max.unwrap_or(256))
        } else {
            let n = min.unwrap_or(0);
            (n, n)
        }
    }

    /// Every `matches` clause of a string constraint in source order, resolved
    /// to regex text and its optional constant name, without diagnostics.
    fn string_pattern(
        &self,
        package: Package,
        constraint: Option<&ast::Constraint>,
    ) -> Vec<(Option<String>, Option<String>)> {
        constraint
            .into_iter()
            .flat_map(ast::Constraint::match_patterns)
            .filter_map(|match_literal| match literal_kind(&match_literal) {
                LitKind::Regex(text) => Some((Some(text), None)),
                LitKind::Reference(reference) => {
                    Some(match self.const_regex_value_in(package, &reference) {
                        Some((text, canonical)) => (Some(text), Some(canonical)),
                        None => (None, Some(reference.name)),
                    })
                }
                _ => None,
            })
            .collect()
    }

    /// Resolves a canonical IR reference (`Speed` same-package,
    /// `ridl.std.Name` cross-package) to its declaration symbol.
    fn resolve_canonical(&self, canonical: &str) -> Option<Symbol> {
        match canonical.rsplit_once('.') {
            Some((package, name)) => {
                let handle = self.package_handle(package)?;
                declared_symbols(self.db, handle).get(name).cloned()
            }
            None => declared_symbols(self.db, self.pkg).get(canonical).cloned(),
        }
    }

    // --- field types ------------------------------------------------------

    fn lower_field_type(&mut self, field_type: &ast::FieldType, map_key: bool) -> LoweredType {
        match field_type {
            ast::FieldType::Optional(optional) => {
                let mut lowered = optional
                    .field_type()
                    .map(|inner| self.lower_field_type(&inner, map_key))
                    .unwrap_or_else(|| {
                        LoweredType::plain(v2::FieldType {
                            optional: false,
                            kind: None,
                        })
                    });
                lowered.ty.optional = true;
                lowered
            }
            ast::FieldType::Path(path) => self.lower_named_type(path),
            ast::FieldType::Primitive(node) => self.lower_primitive_type(node, map_key),
            ast::FieldType::Tuple(tuple) => {
                // TYPL-215 checks exact repeats first, then RIDL-149 checks
                // distinct names under snake_case, as in a struct. Both fields
                // still lower, and each tuple has its own name scope.
                let mut declared: HashMap<String, TextRange> = HashMap::new();
                let mut projected: HashMap<String, (String, TextRange)> = HashMap::new();
                let fields = tuple
                    .fields()
                    .map(|field| {
                        let name = member_name(field.name());
                        if let Some(name) = &name {
                            let range = member_name_range(field.name(), field.syntax());
                            if let Some(first) = declared.get(name).copied() {
                                self.duplicate_field(name, range, first, FieldContainer::Tuple);
                            } else {
                                declared.insert(name.clone(), range);
                                let projection = snake_case(name);
                                if let Some((first_name, first)) =
                                    projected.get(&projection).cloned()
                                {
                                    self.colliding_projected_name(
                                        name,
                                        &first_name,
                                        &Collision::Snake(projection),
                                        range,
                                        first,
                                    );
                                } else {
                                    projected.insert(projection, (name.clone(), range));
                                }
                            }
                        }
                        v2::TupleField {
                            name: name.unwrap_or_default(),
                            r#type: field
                                .field_type()
                                .map(|inner| self.lower_field_type(&inner, false).ty),
                        }
                    })
                    .collect();
                LoweredType::plain(v2::FieldType {
                    optional: false,
                    kind: Some(v2::field_type::Kind::Tuple(v2::TupleType { fields })),
                })
            }
            ast::FieldType::Array(array) => {
                let element = array
                    .element()
                    .map(|inner| Box::new(self.lower_field_type(&inner, false).ty));
                let (min, max) = self.collection_bounds(
                    array.bound(),
                    array.syntax().text_range(),
                    DiagCode::TYPL_201,
                    "array",
                );
                LoweredType::plain(v2::FieldType {
                    optional: false,
                    kind: Some(v2::field_type::Kind::Array(Box::new(v2::ArrayType {
                        element,
                        min,
                        max,
                    }))),
                })
            }
            ast::FieldType::Map(map) => {
                let key = map.key().map(|inner| Box::new(self.lower_map_key(&inner)));
                let value = map
                    .value()
                    .map(|inner| Box::new(self.lower_field_type(&inner, false).ty));
                let (min, max) = self.collection_bounds(
                    map.bound(),
                    map.syntax().text_range(),
                    DiagCode::TYPL_202,
                    "map",
                );
                LoweredType::plain(v2::FieldType {
                    optional: false,
                    kind: Some(v2::field_type::Kind::Map(Box::new(v2::MapType {
                        key,
                        value,
                        min,
                        max,
                    }))),
                })
            }
        }
    }

    fn lower_named_type(&mut self, path: &ast::PathType) -> LoweredType {
        match self.resolve_type_path(path) {
            PathTarget::Symbol(symbol) => {
                let scalar_bounds = (symbol.kind == SymbolKind::Type)
                    .then(|| self.named_scalar_bounds(&symbol))
                    .flatten();
                // A field typed by a named string/bytes `type` carries that
                // type's length bound and `matches` pattern for init validation
                // (the T14 field-init obligation; TYPL-109).
                let init_constraint = (symbol.kind == SymbolKind::Type)
                    .then(|| self.named_init_constraint(&symbol))
                    .flatten();
                LoweredType {
                    ty: v2::FieldType {
                        optional: false,
                        kind: Some(v2::field_type::Kind::Named(self.canonical_ref(&symbol))),
                    },
                    scalar_bounds,
                    init_constraint,
                }
            }
            PathTarget::Unresolved(written) => LoweredType::plain(v2::FieldType {
                optional: false,
                kind: Some(v2::field_type::Kind::Named(written)),
            }),
        }
    }

    fn lower_primitive_type(&mut self, node: &ast::PrimitiveType, map_key: bool) -> LoweredType {
        let (primitive, class) = primitive_of(node);
        let span = node.syntax().text_range();
        match node.constraint() {
            Some(constraint) => {
                // An inline constrained scalar (§5.2, §15.3): the constraint
                // nests inside the primitive in field position. The enclosing
                // Field's declared_init/init are authoritative; the nested
                // TypeDef's stay unset.
                let parts = self.lower_scalar(class, Some(constraint), span);
                let bounds = (parts.min.clone(), parts.max.clone());
                // An inline string/bytes scalar carries its length bound and
                // `matches` pattern for init validation (TYPL-109); a numeric
                // inline scalar validates through `scalar_bounds`.
                let init_constraint = parts.constraint.clone();
                LoweredType {
                    ty: v2::FieldType {
                        optional: false,
                        kind: Some(v2::field_type::Kind::InlineScalar(Box::new(v2::TypeDef {
                            backing: Some(v2::Backing {
                                kind: Some(v2::backing::Kind::Primitive(primitive as i32)),
                            }),
                            constraint: parts.constraint,
                            declared_init: None,
                            init: None,
                            width: parts.width,
                        }))),
                    },
                    scalar_bounds: Some(bounds),
                    init_constraint,
                }
            }
            None => {
                // §12.2 admits a bare `string`/`bytes` as a map key, where
                // §15.3 keeps it out of a field position. §4.4–§4.5's `[0..256]`
                // default applies there the same way it applies everywhere
                // else, with the same TYPL-103 warning, so the IR always
                // carries a length bound for the key (#457).
                if map_key && matches!(class, BackingClass::Str | BackingClass::Bytes) {
                    let parts = self.lower_scalar(class, None, span);
                    return LoweredType {
                        ty: v2::FieldType {
                            optional: false,
                            kind: Some(v2::field_type::Kind::InlineScalar(Box::new(v2::TypeDef {
                                backing: Some(v2::Backing {
                                    kind: Some(v2::backing::Kind::Primitive(primitive as i32)),
                                }),
                                constraint: parts.constraint.clone(),
                                declared_init: None,
                                init: None,
                                width: parts.width,
                            }))),
                        },
                        scalar_bounds: Some((parts.min, parts.max)),
                        init_constraint: parts.constraint,
                    };
                }
                if !map_key {
                    match class {
                        // §15.3: bare string/bytes never appear directly as a
                        // field or tuple-field type.
                        BackingClass::Str | BackingClass::Bytes => self.error(
                            DiagCode::TYPL_208,
                            span,
                            format!(
                                "`{}` must not be used directly as a field type — define a named `type`",
                                primitive_noun(class)
                            ),
                        ),
                        BackingClass::Integer => self.warning(
                            DiagCode::TYPL_101,
                            span,
                            "`integer` without a range constraint".to_string(),
                        ),
                        BackingClass::Float => self.warning(
                            DiagCode::TYPL_102,
                            span,
                            "`float` without both a range and a `step`".to_string(),
                        ),
                        BackingClass::Boolean | BackingClass::Unknown => {}
                    }
                }
                LoweredType::plain(v2::FieldType {
                    optional: false,
                    kind: Some(v2::field_type::Kind::Primitive(primitive as i32)),
                })
            }
        }
    }

    /// Lowers a map key, enforcing the §12.2 key shape: a named string type
    /// or a primitive (TYPL-209).
    fn lower_map_key(&mut self, key: &ast::FieldType) -> v2::FieldType {
        match key {
            ast::FieldType::Primitive(_) => self.lower_field_type(key, true).ty,
            ast::FieldType::Path(path) => match self.resolve_type_path(path) {
                PathTarget::Symbol(symbol) => {
                    if !(symbol.kind == SymbolKind::Type && self.type_is_string_backed(&symbol)) {
                        self.error(
                            DiagCode::TYPL_209,
                            path.syntax().text_range(),
                            format!(
                                "map key `{}` is not a named string type or a primitive",
                                symbol.name
                            ),
                        );
                    }
                    v2::FieldType {
                        optional: false,
                        kind: Some(v2::field_type::Kind::Named(self.canonical_ref(&symbol))),
                    }
                }
                PathTarget::Unresolved(written) => v2::FieldType {
                    optional: false,
                    kind: Some(v2::field_type::Kind::Named(written)),
                },
            },
            _ => {
                self.error(
                    DiagCode::TYPL_209,
                    key.syntax().text_range(),
                    "map key is not a named string type or a primitive".to_string(),
                );
                self.lower_field_type(key, true).ty
            }
        }
    }

    fn type_is_string_backed(&self, symbol: &Symbol) -> bool {
        matches!(
            self.find_definition(symbol),
            Some(Definition::Type(decl))
                if matches!(
                    decl.backing(),
                    Some(ast::Backing::Primitive(node)) if node.string_token().is_some()
                )
        )
    }

    /// Checks the limits of a length or count on `string`, `bytes`, an array
    /// or a map. TYPL-111 reports a non-numeric literal or a number that is
    /// negative, fractional or above `u64::MAX`. The checker also reports
    /// TYPL-104 for a minimum above the maximum. Returns whether every written
    /// limit lies in the domain.
    ///
    /// `default_max` is given for `string` and `bytes`, and is the maximum of
    /// `[n..]`. All four forms report a non-numeric name as a range bound does.
    fn check_length_bound(&mut self, bound: &LengthLimits, default_max: Option<u64>) -> bool {
        let what = if default_max.is_some() {
            "length bound"
        } else {
            "count"
        };
        let mut valid = true;
        let mut limits = [None, None];
        for (slot, literal) in limits.iter_mut().zip([&bound.min, &bound.max]) {
            let Some(literal) = literal else {
                continue;
            };
            let value = self.resolve_bound(literal, what);
            let written = match &value {
                Some(value) => {
                    let negative = value.0.numer().sign() == num_bigint::Sign::Minus;
                    if !negative && exact_to_u64(value).is_some() {
                        *slot = Some(value.clone());
                        continue;
                    }
                    value.to_decimal_string()
                }
                // A constant reference is reported where it is resolved.
                None if !matches!(literal_kind(literal), LitKind::Reference(_)) => {
                    literal.syntax().text().to_string()
                }
                None => {
                    valid = false;
                    continue;
                }
            };
            self.error(
                DiagCode::TYPL_111,
                literal.syntax().text_range(),
                format!("{what} {written} is not a whole number in `[0..2^64-1]`"),
            );
            valid = false;
        }
        let [min, max] = limits;
        let Some(min) = min else {
            return valid;
        };
        let (max, which) = match (max, default_max) {
            (Some(max), _) => (max, "maximum"),
            (None, Some(default)) if bound.range && bound.max.is_none() => (
                ExactValue(num_bigint::BigInt::from(default).into()),
                "the default maximum",
            ),
            _ => return valid,
        };
        if validate_range(&min, &max).is_some() {
            self.error(
                DiagCode::TYPL_104,
                bound.span,
                format!(
                    "length minimum {} is greater than {which} {}",
                    min.to_decimal_string(),
                    max.to_decimal_string()
                ),
            );
        }
        valid
    }

    fn collection_bounds(
        &mut self,
        bound: Option<ast::Bound>,
        span: TextRange,
        code: DiagCode,
        what: &str,
    ) -> (u64, u64) {
        let Some(bound) = bound else {
            self.error(code, span, format!("{what} without explicit bounds"));
            return (0, 0);
        };
        // Without a closing bracket the parser can take the name of the
        // next field for the count. It already reported the missing bracket.
        if bound.syntax().next_sibling_or_token().is_some()
            && !self.check_length_bound(&LengthLimits::of_bound(&bound), None)
        {
            // Reported; a missing-bounds report would misstate the cause.
            return (0, 0);
        }
        let min = bound
            .min()
            .and_then(|literal| self.numeric_literal(&literal))
            .and_then(|value| exact_to_u64(&value));
        let (min, max) = if bound.dotdot_token().is_some() {
            let max = bound
                .max()
                .and_then(|literal| self.numeric_literal(&literal))
                .and_then(|value| exact_to_u64(&value));
            match max {
                Some(max) => (min.unwrap_or(0), max),
                None => {
                    // `[T; 0..]` — an open upper bound is unbounded.
                    self.error(code, span, format!("{what} without explicit bounds"));
                    (min.unwrap_or(0), 0)
                }
            }
        } else {
            let n = min.unwrap_or(0);
            (n, n)
        };
        // TYPL-111: a fixed count is the length of a fixed-size array in the
        // generated code, which the target cannot hold past `int64`.
        if what == "array" && min == max && i64::try_from(min).is_err() {
            self.error(
                DiagCode::TYPL_111,
                bound.syntax().text_range(),
                format!("array count {min} is outside the `int64` domain `[-2^63..2^63-1]`"),
            );
        }
        (min, max)
    }

    // --- enums, enum sets -------------------------------------------------

    fn lower_enum(&mut self, decl: &ast::EnumDef) -> v2::EnumDef {
        // Pre-pass over the tombstones for TYPL-210/211.
        let mut reserved_names: HashSet<String> = HashSet::new();
        let mut reserved_values: HashSet<i64> = HashSet::new();
        for entry in decl.reserved() {
            self.record_reserved(&entry, &mut reserved_names, &mut reserved_values);
        }

        let mut values = Vec::new();
        let mut reserved = Vec::new();
        let mut seen: HashSet<i64> = HashSet::new();
        // TYPL-216, keyed on the raw source name.
        let mut declared_values: HashMap<String, TextRange> = HashMap::new();
        // RIDL-149 over the values' Rust spelling; see
        // `check_enum_value_projection`.
        let mut pascal_values: HashMap<String, (String, TextRange)> = HashMap::new();
        // Values and tombstones interleave in source order; the typed
        // iterators are per-kind, so walk the children directly.
        for child in decl.syntax().children() {
            if let Some(entry) = ast::ReservedEntry::cast(child.clone()) {
                // The retired identity of an enum tombstone is the value, not
                // an ordinal slot (§7.4).
                self.reserved_doc_links(&entry);
                reserved.push(lower_reserved(&entry, 0));
                continue;
            }
            let Some(value_node) = ast::EnumValue::cast(child) else {
                continue;
            };
            let Some(name) = member_name(value_node.name()) else {
                continue;
            };
            if reserved_names.contains(&name) {
                self.error(
                    DiagCode::TYPL_210,
                    member_name_range(value_node.name(), value_node.syntax()),
                    format!("enum value `{name}` re-declares a `reserved` name"),
                );
            }
            // RIDL-307 (warning): an `error` enum must not re-declare a
            // Stratum-2 contract-error category name — reserved vocabulary
            // (ridl §10.2). Checked wherever error enums lower, both profiles.
            if decl.is_error() && STRATUM_2_CATEGORIES.contains(&name.as_str()) {
                self.warning(
                    DiagCode::RIDL_307,
                    member_name_range(value_node.name(), value_node.syntax()),
                    format!(
                        "`error` enum value `{name}` is a reserved Stratum-2 contract-error category — choose a different name"
                    ),
                );
            }
            // TYPL-216 runs before the integer checks, because a name is
            // declared whether or not its integer is valid, and before
            // RIDL-149, because an exact duplicate collides trivially under
            // any name transform (issue #554).
            let name_range = member_name_range(value_node.name(), value_node.syntax());
            let duplicate_name = match declared_values.get(&name).copied() {
                Some(first) => {
                    self.duplicate_enum_value(&name, name_range, first);
                    true
                }
                None => {
                    declared_values.insert(name.clone(), name_range);
                    false
                }
            };
            let literal = value_node.value();
            let value = literal
                .as_ref()
                .and_then(|literal| match literal_kind(literal) {
                    LitKind::Number { value } => exact_to_i64(&value),
                    _ => None,
                });
            let Some(value) = value else {
                // §8: all values explicitly assigned; a missing or non-integer
                // value cannot carry a wire identity, so the entry is skipped.
                self.error(
                    DiagCode::TYPL_203,
                    name_range,
                    format!("enum value `{name}` has no explicit integer value"),
                );
                continue;
            };
            let value_range = literal
                .as_ref()
                .map(|literal| literal.syntax().text_range())
                .unwrap_or_default();
            if i32::try_from(value).is_err() {
                self.error(
                    DiagCode::TYPL_225,
                    value_range,
                    format!("enum value `{name}` = {value} is outside the `int32` range -2147483648..=2147483647"),
                );
            }
            if reserved_values.contains(&value) {
                self.error(
                    DiagCode::TYPL_210,
                    value_range,
                    format!("enum value {value} re-uses a `reserved` value"),
                );
            }
            if !seen.insert(value) {
                self.error(
                    DiagCode::TYPL_203,
                    value_range,
                    format!("duplicate enum value {value}"),
                );
            }
            // A value skipped above for a missing integer is not emitted, so
            // it is not in RIDL-149's namespace.
            if !duplicate_name {
                self.check_enum_value_projection(&name, name_range, &mut pascal_values);
                // RIDL-149 against the variant the generated code of an open
                // enum reserves: `Unknown`, which holds an undeclared value.
                if decl.is_open() && pascal_case(&name) == "Unknown" {
                    self.error(
                        DiagCode::RIDL_149,
                        name_range,
                        format!(
                            "enum value `{name}` becomes `Unknown` under the pascal_case name \
                             transform, which is the variant the generated code of an open enum \
                             reserves for an undeclared value, so a target whose namespace is \
                             PascalCase would carry one identifier twice"
                        ),
                    );
                }
            }
            let doc_info = docs::scan(&value_node.doc_comments());
            let (links, see) = self.doc_links(&doc_info);
            values.push(v2::EnumValue {
                name,
                value,
                doc: doc_info.doc,
                links,
                see,
                since: doc_info.since,
            });
        }
        // Judged on the source: a value that is refused above is still
        // declared.
        if !decl.is_open() && decl.values().next().is_none() && body_parsed(decl.syntax()) {
            self.error(
                DiagCode::TYPL_227,
                name_range(decl),
                "enum declares no value, so no value of the type exists".to_owned(),
            );
        }
        if decl.is_open() && values.is_empty() {
            self.warning(
                DiagCode::TYPL_413,
                name_range(decl),
                "open enum declares no value: every value is unknown".to_owned(),
            );
        }
        v2::EnumDef {
            values,
            reserved,
            open: decl.is_open(),
        }
    }

    fn lower_enum_set(&mut self, decl: &ast::EnumSetDef) -> v2::EnumSetDef {
        let mut backing_enum = None;
        let mut bits: Vec<v2::EnumValue> = Vec::new();

        if let Some(backing_ref) = decl.backing_ref() {
            // The derived form (§9.2): copy the backing enum's values so
            // consumers never chase the reference.
            match self.resolve_type_path(&backing_ref) {
                PathTarget::Symbol(symbol) if symbol.kind == SymbolKind::Enum => {
                    backing_enum = Some(self.canonical_ref(&symbol));
                    if let Some(Definition::Enum(enum_decl)) = self.find_definition(&symbol) {
                        for value in enum_decl.values() {
                            let Some(name) = member_name(value.name()) else {
                                continue;
                            };
                            let Some(bit) =
                                value
                                    .value()
                                    .and_then(|literal| match literal_kind(&literal) {
                                        LitKind::Number { value } => exact_to_i64(&value),
                                        _ => None,
                                    })
                            else {
                                continue;
                            };
                            bits.push(v2::EnumValue {
                                name,
                                value: bit,
                                doc: String::new(),
                                links: Vec::new(),
                                see: Vec::new(),
                                since: Vec::new(),
                            });
                        }
                    }
                }
                PathTarget::Symbol(symbol) => {
                    self.error(
                        DiagCode::NONE,
                        backing_ref.syntax().text_range(),
                        format!(
                            "expected an enum, but `{}` names {} {}",
                            symbol.name,
                            kind_article(symbol.kind),
                            kind_noun(symbol.kind)
                        ),
                    );
                    backing_enum = Some(self.canonical_ref(&symbol));
                }
                PathTarget::Unresolved(written) => backing_enum = Some(written),
            }
        } else {
            // The standalone form (§9.1).
            // TYPL-218, keyed on the raw source name.
            let mut declared_bits: HashMap<String, TextRange> = HashMap::new();
            for bit in decl.bits() {
                let Some(name) = member_name(bit.name()) else {
                    continue;
                };
                // TYPL-218 runs before the position checks, because a name is
                // declared whether or not its position is valid (issue #565).
                let name_range = member_name_range(bit.name(), bit.syntax());
                match declared_bits.get(&name).copied() {
                    Some(first) => self.duplicate_enum_set_bit(&name, name_range, first),
                    None => {
                        declared_bits.insert(name.clone(), name_range);
                    }
                }
                let Some(literal) = bit.value() else {
                    continue;
                };
                // A position that does not lower is refused, never skipped
                // in silence (issue #579).
                let position = match literal_kind(&literal) {
                    LitKind::Number { value } if value.0.is_integer() => exact_to_i64(&value)
                        .ok_or((
                            DiagCode::TYPL_111,
                            "is outside the int64 domain (bits 0..63)",
                        )),
                    _ => Err((
                        DiagCode::TYPL_219,
                        "is not a number with an integer value — a bit position is an integer from 0 to 63 (typl §9.1)",
                    )),
                };
                let value = match position {
                    Ok(value) => value,
                    Err((code, reason)) => {
                        self.error(
                            code,
                            literal.syntax().text_range(),
                            format!(
                                "enumset bit `{name}` has position `{}`, which {reason}",
                                significant_text(literal.syntax())
                            ),
                        );
                        continue;
                    }
                };
                if bits.iter().any(|existing| existing.value == value) {
                    self.error(
                        DiagCode::TYPL_207,
                        literal.syntax().text_range(),
                        format!("duplicate enumset bit position {value}"),
                    );
                }
                let doc_info = docs::scan(&bit.doc_comments());
                let (links, see) = self.doc_links(&doc_info);
                bits.push(v2::EnumValue {
                    name,
                    value,
                    doc: doc_info.doc,
                    links,
                    see,
                    since: doc_info.since,
                });
            }
        }

        // `enumset_width` saturates past bit 63 with no error; the checker
        // owns the domain rejection — the language layer is int64 (§9.3).
        let mut highest = 0u32;
        for bit in &bits {
            if bit.value < 0 || bit.value > 63 {
                self.error(
                    DiagCode::TYPL_111,
                    name_range(decl),
                    format!(
                        "enumset bit position {} is outside the int64 domain (bits 0..63)",
                        bit.value
                    ),
                );
            } else {
                highest = highest.max(bit.value as u32);
            }
        }
        // RIDL-149 against the accessor the generated code of an open enum
        // set carries beside its bit constants: `unknown_bits` in Rust and
        // `unknownBits` in TypeScript.
        if decl.is_open() {
            for reserved in ["unknown_bits", "unknownBits"] {
                if bits.iter().any(|bit| bit.name == reserved) {
                    self.error(
                        DiagCode::RIDL_149,
                        name_range(decl),
                        format!(
                            "enumset bit `{reserved}` has the name of the accessor the generated \
                             code of an open enum set reserves for the bits outside the declared \
                             ones, so a target would carry one identifier twice"
                        ),
                    );
                }
            }
        }
        if decl.is_open() && bits.is_empty() {
            self.warning(
                DiagCode::TYPL_413,
                name_range(decl),
                "open enum set declares no bit: every bit is unknown".to_owned(),
            );
        }
        v2::EnumSetDef {
            backing_enum,
            bits,
            width: v2::IntWidth::from(enumset_width(highest)) as i32,
            open: decl.is_open(),
        }
    }

    // --- unions -----------------------------------------------------------

    fn lower_union(&mut self, decl: &ast::UnionDef) -> v2::UnionDef {
        let mut reserved_names: HashSet<String> = HashSet::new();
        let mut reserved_values: HashSet<i64> = HashSet::new();
        for entry in decl.reserved() {
            self.record_reserved(&entry, &mut reserved_names, &mut reserved_values);
        }

        if decl.arms().next().is_none() && body_parsed(decl.syntax()) {
            self.error(
                DiagCode::TYPL_227,
                name_range(decl),
                "union declares no arm, so no value of the type exists".to_owned(),
            );
        }

        // TYPL-217, keyed on the raw source name.
        let mut declared_arms: HashMap<String, TextRange> = HashMap::new();
        // RIDL-149 over one union's arms, keyed on both pinned transforms
        // (ADR-0016 decision 3 as amended). A `reserved` arm is not in the
        // namespace — it emits no variant, which is why `emit_union` skips
        // it — so only the arms below are recorded.
        let mut snake_arms: HashMap<String, (String, TextRange)> = HashMap::new();
        let mut camel_arms: HashMap<String, (String, TextRange)> = HashMap::new();

        let mut arms = Vec::new();
        let mut reserved = Vec::new();
        // (arm index, is_error) for every arm whose type resolved.
        let mut resolved_kinds: Vec<bool> = Vec::new();
        let mut all_resolved = true;
        let mut ordinal = 0u32;
        // Arms and tombstones interleave in source order and share the
        // ordinal counter (§7.4).
        for child in decl.syntax().children() {
            if let Some(entry) = ast::ReservedEntry::cast(child.clone()) {
                ordinal += 1;
                self.reserved_doc_links(&entry);
                reserved.push(lower_reserved(&entry, ordinal));
                continue;
            }
            let Some(arm) = ast::UnionArm::cast(child) else {
                continue;
            };
            ordinal += 1;
            let Some(name) = member_name(arm.name()) else {
                continue;
            };
            if reserved_names.contains(&name) {
                self.error(
                    DiagCode::TYPL_210,
                    member_name_range(arm.name(), arm.syntax()),
                    format!("union arm `{name}` re-declares a `reserved` name"),
                );
            }
            // TYPL-217: an arm name repeated verbatim is not a collision
            // after a transform — the transform did nothing — so it is
            // reported here and held out of the projection maps rather than
            // reported with a RIDL-149 message that would describe one
            // (issue #452).
            let arm_range = member_name_range(arm.name(), arm.syntax());
            if let Some(first) = declared_arms.get(&name).copied() {
                self.duplicate_union_arm(&name, arm_range, first);
            } else {
                declared_arms.insert(name.clone(), arm_range);
                self.check_arm_projection(&name, arm_range, &mut snake_arms, &mut camel_arms);
            }
            let (type_ref, arm_is_error) = match arm.type_ref() {
                Some(path) => {
                    if let Some(keyword) = primitive_path_keyword(&path) {
                        // §10: arms reference named types only.
                        self.error(
                            DiagCode::TYPL_204,
                            path.syntax().text_range(),
                            format!("union arm `{name}` has primitive type `{keyword}` — arms reference named types only"),
                        );
                        all_resolved = false;
                        (keyword, None)
                    } else {
                        match self.resolve_type_path(&path) {
                            PathTarget::Symbol(symbol) => {
                                (self.canonical_ref(&symbol), Some(symbol.is_error))
                            }
                            PathTarget::Unresolved(written) => {
                                all_resolved = false;
                                (written, None)
                            }
                        }
                    }
                }
                None => {
                    all_resolved = false;
                    (String::new(), None)
                }
            };
            if let Some(is_error) = arm_is_error {
                resolved_kinds.push(is_error);
            }
            let doc_info = docs::scan(&arm.doc_comments());
            let (links, see) = self.doc_links(&doc_info);
            arms.push(v2::UnionArm {
                name,
                ordinal,
                type_ref,
                doc: doc_info.doc,
                links,
                see,
                since: doc_info.since,
            });
        }

        // Error/result analysis (§10.1–§10.2), on fully resolved unions only —
        // an unresolved arm already carries its own diagnostic.
        let mut is_result = false;
        if decl.is_error() {
            // TYPL-214: every arm of an `error union` is error-typed.
            for child in decl.syntax().children() {
                let Some(arm) = ast::UnionArm::cast(child) else {
                    continue;
                };
                let Some(path) = arm.type_ref() else { continue };
                if primitive_path_keyword(&path).is_some() {
                    continue;
                }
                let Some(symbol) = self.lookup_path(&path) else {
                    continue;
                };
                if symbol.kind == SymbolKind::Const {
                    continue;
                }
                if !symbol.is_error {
                    let name = member_name(arm.name()).unwrap_or_default();
                    self.error(
                        DiagCode::TYPL_214,
                        path.syntax().text_range(),
                        format!("`error union` arm `{name}` is not error-typed"),
                    );
                }
            }
        } else if all_resolved && !resolved_kinds.is_empty() {
            let error_arms = resolved_kinds.iter().filter(|is_error| **is_error).count();
            let success_arms = resolved_kinds.len() - error_arms;
            if error_arms > 0 && success_arms > 0 {
                // §10.2: a mix is a result union only as exactly one success
                // arm plus one error arm.
                if error_arms == 1 && success_arms == 1 {
                    is_result = true;
                } else {
                    self.error(
                        DiagCode::TYPL_213,
                        name_range(decl),
                        format!(
                            "union mixes {success_arms} success and {error_arms} error arms — a result union has exactly one of each"
                        ),
                    );
                }
            }
        }

        v2::UnionDef {
            arms,
            is_result,
            reserved,
        }
    }

    /// Records one `reserved` entry into the name/value sets, warning on a
    /// duplicate (TYPL-211). The "dangling" half of the §16.3 rule needs the
    /// previous IR snapshot and belongs to `ridl-diff`.
    fn record_reserved(
        &mut self,
        entry: &ast::ReservedEntry,
        names: &mut HashSet<String>,
        values: &mut HashSet<i64>,
    ) {
        if let Some(name) = member_name(entry.name()) {
            if !names.insert(name.clone()) {
                self.warning(
                    DiagCode::TYPL_211,
                    entry.syntax().text_range(),
                    format!("duplicate `reserved` entry `{name}`"),
                );
            }
            return;
        }
        self.check_reserved_value(entry);
        if let Some(value) = entry
            .literal()
            .and_then(|literal| match literal_kind(&literal) {
                LitKind::Number { value } => exact_to_i64(&value),
                _ => None,
            })
            && !values.insert(value)
        {
            self.warning(
                DiagCode::TYPL_211,
                entry.syntax().text_range(),
                format!("duplicate `reserved` entry {value}"),
            );
        }
    }

    // --- the interaction structural pass ----------------------------
    //
    // Diagnostics only — the IR is untouched until task 6. The task 3 parser
    // over-approximates the interaction grammar deliberately; every
    // over-approximation is narrowed here so none leaks to IR lowering:
    //
    // - payloads and params parse as any `FieldType` → narrowed to the
    //   Appendix C shapes (named type; `fixed` also arrays; params also
    //   streams) with pointed FORM-102 messages;
    // - the `error` modifier parses on `interface` → TYPL-212;
    // - a return type parses on `command` → RIDL-104;
    // - timing parses on `fixed` → RIDL-106: `fixed` is the one kind that
    //   carries none since ADR-0015 decision 2 admitted the range form on
    //   `command` and `query`; a strict period on those two is
    //   RIDL-103, resolved in the timing pass rather than here;
    // - an attr block parses on `signal`/`event`/`fixed` → RIDL-106 on
    //   `fixed`; predicates draw RIDL-301/-302, keys the gf §4.3 allow-list
    //   (FORM-106/-107/-108);
    // - an init value parses on `event` and `fixed` (Appendix C shows the
    //   parser's acceptance) → FORM-102;
    // - a typl declaration parses inside an interface or service body →
    //   RIDL-107, raised by the parser where the keyword is recognised;
    // - a stream `<T>` parses in every type position → RIDL-201 on
    //   signal/event payloads, FORM-102 on `fixed`, TYPL-301 elsewhere
    //   (struct fields and collections, ridl §12.3), via
    //   [`Checker::check_stream_positions`];
    // - timing and attrs parse in either order → no separate order rule: a
    //   command or query legally carries both since ADR-0015 decision 2, the
    //   AST accessors read each child wherever it sits, and the postfix-order
    //   question is recorded in the tracker.

    /// TYPL-111: a `reserved` value outside the `int64` domain has no IR
    /// representation, so `lower_reserved` would drop it.
    fn check_reserved_value(&mut self, entry: &ast::ReservedEntry) {
        if let Some(literal) = entry.literal()
            && let LitKind::Number { value } = literal_kind(&literal)
            && value.0.is_integer()
            && outside_int64(&value)
        {
            self.error(
                DiagCode::TYPL_111,
                literal.syntax().text_range(),
                format!(
                    "`reserved` value {} is outside the `int64` domain `[-2^63..2^63-1]`",
                    value.to_decimal_string()
                ),
            );
        }
    }

    /// The reserved names of an interaction body, each with the span of its
    /// first entry, which RIDL-401 points at. A later entry for one name or
    /// one value is TYPL-211: it holds an ordinal of its own, as every entry
    /// does (ridl §11).
    fn reserved_slots(
        &mut self,
        members: impl Iterator<Item = ast::InterfaceMember>,
    ) -> HashMap<String, TextRange> {
        let mut names: HashMap<String, TextRange> = HashMap::new();
        let mut values: HashMap<i64, TextRange> = HashMap::new();
        for member in members {
            let ast::InterfaceMember::Reserved(entry) = member else {
                continue;
            };
            self.check_reserved_value(&entry);
            let range = member_name_range(entry.name(), entry.syntax());
            let (written, first) = if let Some(name) = member_name(entry.name()) {
                match names.entry(name.clone()) {
                    Entry::Occupied(first) => (name, *first.get()),
                    Entry::Vacant(slot) => {
                        slot.insert(range);
                        continue;
                    }
                }
            } else if let Some(value) =
                entry
                    .literal()
                    .and_then(|literal| match literal_kind(&literal) {
                        LitKind::Number { value } => exact_to_i64(&value),
                        _ => None,
                    })
            {
                match values.entry(value) {
                    Entry::Occupied(first) => (value.to_string(), *first.get()),
                    Entry::Vacant(slot) => {
                        slot.insert(
                            entry
                                .literal()
                                .map_or(range, |literal| literal.syntax().text_range()),
                        );
                        continue;
                    }
                }
            } else {
                continue;
            };
            let file = self.file_ids[self.current_file];
            self.diagnostics.push(Diagnostic {
                code: DiagCode::TYPL_211,
                severity: Severity::Warning,
                message: format!(
                    "duplicate `reserved` entry `{written}`: the second entry holds an ordinal \
                     of its own"
                ),
                primary: Span {
                    file,
                    range: entry.syntax().text_range(),
                },
                labels: vec![Label {
                    span: Span { file, range: first },
                    message: format!("`{written}` is first reserved here"),
                }],
                fixits: Vec::new(),
            });
        }
        names
    }

    /// RIDL-401: an interaction re-declaring a name a `reserved` tombstone
    /// retired. The secondary label points at the tombstone, so the reader does
    /// not have to search the body for what the message is talking about.
    fn redeclared_reserved(&mut self, name: &str, range: TextRange, tombstone: TextRange) {
        self.error_with_label(
            DiagCode::RIDL_401,
            range,
            format!(
                "`{name}` is retired: this body reserves the name, and a retired name keeps its \
                 wire identity for ever, so a consumer still holding the old contract would read \
                 this interaction as the retired one. Give it a different name (ridl §11)"
            ),
            tombstone,
            format!("`{name}` is retired here"),
        );
    }

    /// RIDL-402: two interactions of one body declaring the same name. The
    /// secondary label points at the declaration that wins, because which of
    /// the two survives is the part a reader cannot guess.
    fn duplicate_interaction(&mut self, name: &str, range: TextRange, first: TextRange) {
        self.error_with_label(
            DiagCode::RIDL_402,
            range,
            format!(
                "`{name}` is already declared in this body — a name identifies one interaction, \
                 so this second declaration is dropped and takes no slot of its own. Rename it, \
                 or fold the two into one declaration (ridl §14.1)"
            ),
            first,
            format!("`{name}` is declared here, and this is the one that is kept"),
        );
    }

    /// TYPL-215: a field name declared twice in one struct or one tuple —
    /// the same source name, not merely a collision after the projection
    /// (that is RIDL-149). Unlike RIDL-402, neither
    /// declaration is dropped: both fields still lower, so the message states
    /// the rule and points at the first declaration without claiming a
    /// winner.
    fn duplicate_field(
        &mut self,
        name: &str,
        range: TextRange,
        first: TextRange,
        container: FieldContainer,
    ) {
        let (noun, section) = match container {
            FieldContainer::Struct => ("struct", "§7"),
            FieldContainer::Tuple => ("tuple", "§11"),
        };
        self.error_with_label(
            DiagCode::TYPL_215,
            range,
            format!(
                "`{name}` is already declared in this {noun} — a name identifies one field. \
                 Rename or remove one of them (typl {section})"
            ),
            first,
            format!("`{name}` is declared here"),
        );
    }

    /// TYPL-216: an enum value name declared twice in one `enum` — the same
    /// source name, not merely a collision after the projection (that is
    /// RIDL-149). Unlike RIDL-402, neither declaration is dropped: both
    /// values still lower, so the message states the rule and points at the
    /// first declaration without claiming a winner.
    fn duplicate_enum_value(&mut self, name: &str, range: TextRange, first: TextRange) {
        self.error_with_label(
            DiagCode::TYPL_216,
            range,
            format!(
                "`{name}` is already declared in this enum — a name identifies one value. \
                 Rename or remove one of them (typl §8)"
            ),
            first,
            format!("`{name}` is declared here"),
        );
    }

    /// TYPL-217: a union arm name declared twice in one `union` — the same
    /// source name, not merely a collision after the projection (that is
    /// RIDL-149). Unlike RIDL-402, neither declaration is dropped: both arms
    /// still lower, so the message states the rule and points at the first
    /// declaration without claiming a winner.
    fn duplicate_union_arm(&mut self, name: &str, range: TextRange, first: TextRange) {
        self.error_with_label(
            DiagCode::TYPL_217,
            range,
            format!(
                "`{name}` is already declared in this union — a name identifies one arm. \
                 Rename or remove one of them (typl §10)"
            ),
            first,
            format!("`{name}` is declared here"),
        );
    }

    /// TYPL-218: a bit name declared twice in one standalone `enumset`.
    /// Neither declaration is dropped: both bits still lower, so the message
    /// states the rule and points at the first declaration without claiming
    /// a winner.
    fn duplicate_enum_set_bit(&mut self, name: &str, range: TextRange, first: TextRange) {
        self.error_with_label(
            DiagCode::TYPL_218,
            range,
            format!(
                "`{name}` is already declared in this enumset — a name identifies one bit. \
                 Rename or remove one of them (typl §9.1)"
            ),
            first,
            format!("`{name}` is declared here"),
        );
    }

    /// RIDL-413: a parameter name declared twice in one parameter list — the
    /// same source name, not merely a collision after the projection (that is
    /// RIDL-149). Unlike RIDL-402, neither declaration is dropped: both
    /// parameters still lower, so the message states the rule and points at
    /// the first declaration without claiming a winner.
    fn duplicate_param(&mut self, name: &str, range: TextRange, first: TextRange) {
        self.error_with_label(
            DiagCode::RIDL_413,
            range,
            format!(
                "`{name}` is already declared in this parameter list — a name identifies one \
                 parameter. Rename or remove one of them (ridl §6.1, §7.1)"
            ),
            first,
            format!("`{name}` is declared here"),
        );
    }

    /// The structural rules of one interface (ridl §16).
    /// Checks one interface and lowers it to its IR shape (ridl §14.0, §11):
    /// the structural diagnostics accumulate exactly as in the
    /// structural pass, and every surviving member lowers to an interaction
    /// `Decl` with its §11 ordinal — the same assignment
    /// [`Checker::lower_service_inline`] makes over a service's inline body.
    fn lower_interface(&mut self, def: &ast::InterfaceDef) -> v2::Interface {
        // TYPL-212: `error` is failure vocabulary for composites only
        // (typl §10.1) — an interface is not one.
        if def.is_error() {
            self.error(
                DiagCode::TYPL_212,
                name_range(def),
                "`error` is not valid on an `interface` declaration — only `struct`, `enum`, and `union`"
                    .to_string(),
            );
        }

        // RIDL-107 (a typl declaration inside the body) is the parser's: it
        // recognises the keyword, recovers the declaration into an ErrorNode,
        // and raises the code there. Raising it a second time here paired every
        // RIDL-107 with a contradicting FORM-102 at the same span.

        // Pre-pass: the reserved tombstone names (ridl §11).
        let reserved = self.reserved_slots(def.members());

        // Pre-pass: the interface's own signals, typed for the contract
        // environment. A `require` on any interaction may read them (ridl §13),
        // including one declared later in the body, so they are gathered before
        // the members are lowered.
        self.interface_name = declared_name(def).unwrap_or_default();
        self.shape_lock_prefix = v2::relative_name(
            self.pkg.unit(self.db),
            &self.package_name,
            &self.interface_name,
        );
        self.interface_internal = def.is_internal();
        self.interface_signals = def
            .members()
            .filter_map(|member| match member {
                ast::InterfaceMember::Signal(signal) => {
                    let name = member_name(signal.name())?;
                    let payload = signal.payload()?;
                    Some((name, self.expr_type_of_field_type(&payload)))
                }
                _ => None,
            })
            .collect();

        // The winner's span is kept so RIDL-402 can point at it.
        let mut seen: HashMap<String, TextRange> = HashMap::new();
        // RIDL-149: two member names that collide after the pinned name
        // transform (ADR-0016 decision 3). Keyed on the projection, holding
        // the first member's source name and span for the label.
        let mut projected: HashMap<String, (String, TextRange)> = HashMap::new();
        let mut interactions = Vec::new();
        let mut ordinal = 0u32;
        for member in def.members() {
            if !matches!(member, ast::InterfaceMember::Reserved(_)) {
                // A member the parser recovered without a name — FORM-101 (no
                // name token) or FORM-105 (a family reserved word used as one)
                // — keeps its ordinal slot but does not lower. An empty
                // `Decl.name` is not a name any backend can emit, and the
                // parser has already reported the source defect, so no second
                // diagnostic is raised here. This is the rule
                // [`Checker::lower_definition`] already applies to a nameless
                // top-level declaration.
                let Some(name) = member_name(member.name()) else {
                    ordinal += 1;
                    continue;
                };
                let range = member_name_range(member.name(), member.syntax());
                if let Some(tombstone) = reserved.get(&name).copied() {
                    self.redeclared_reserved(&name, range, tombstone);
                }
                // RIDL-402: first wins; the loser is excluded from the
                // lowering, is not re-checked, and holds no ordinal slot — the
                // same rule `lower_service_inline` applies below.
                //
                // The map is read and only then written. `HashMap::insert`
                // returns the previous value *and replaces it*, where the
                // `HashSet` this map grew out of kept the existing entry, so
                // writing unconditionally would make the third declaration of
                // one name point its label at the second — which is itself
                // dropped, while the label says it is the one that is kept.
                if let Some(first) = seen.get(&name).copied() {
                    self.duplicate_interaction(&name, range, first);
                    continue;
                }
                // The offender still lowers and holds its ordinal: the error
                // blocks emission, and dropping the member would shift every
                // later ordinal.
                let projection = snake_case(&name);
                if let Some((first_name, first)) = projected.get(&projection).cloned() {
                    self.colliding_projected_name(
                        &name,
                        &first_name,
                        &Collision::Snake(projection),
                        range,
                        first,
                    );
                } else {
                    projected.insert(projection, (name.clone(), range));
                }
                seen.insert(name, range);
            }
            ordinal += 1;
            interactions.extend(self.lower_interaction(&member, ordinal, !def.is_internal()));
        }

        self.interface_signals.clear();
        self.interface_name.clear();
        self.shape_lock_prefix.clear();
        self.interface_internal = false;

        let doc_info = docs::scan(&def.doc_comments());
        let (links, see) = self.doc_links(&doc_info);
        let name = declared_name(def).unwrap_or_default();
        self.deprecated_without_reason(&doc_info, &name, name_range(def));
        let visibility = if def.is_internal() {
            v2::Visibility::Internal
        } else {
            v2::Visibility::Public
        };
        v2::Interface {
            name,
            visibility: visibility as i32,
            doc: doc_info.doc,
            labels: doc_info.labels,
            deprecated: doc_info.deprecated,
            interactions,
            // The identity from `interfaces.lock` (lock design §1, §3); the
            // fold that reads the lock sets both.
            number: 0,
            provisional: false,
            links,
            see,
            since: doc_info.since,
        }
    }

    /// Lowers one surviving interface member to its interaction `Decl`
    /// (ridl §14.1): the doc envelope (typl §14 through the typl doc scanner),
    /// the §11 ordinal, and the kind. Visibility and `is_error` stay unset on
    /// interactions. A nested member lowers to the `NestedMember` kind, with
    /// its instances not yet numbered (ADR-0037); `outer_public` is false for
    /// an `internal` interface. The result is `None` for a nested member whose
    /// type does not resolve to an interface: the checker has reported it, and
    /// the member holds its ordinal slot all the same.
    fn lower_interaction(
        &mut self,
        member: &ast::InterfaceMember,
        ordinal: u32,
        outer_public: bool,
    ) -> Option<v2::Decl> {
        // The interaction name is half of the observer id its contracts carry
        // so it is read before the member lowers.
        let interaction_name = member_name(member.name()).unwrap_or_default();
        let kind = match member {
            ast::InterfaceMember::Signal(signal) => {
                v2::decl::Kind::SignalDef(self.lower_signal(signal))
            }
            ast::InterfaceMember::Event(event) => v2::decl::Kind::EventDef(self.lower_event(event)),
            ast::InterfaceMember::Command(command) => {
                v2::decl::Kind::CommandDef(self.lower_command(command, &interaction_name))
            }
            ast::InterfaceMember::Query(query) => {
                v2::decl::Kind::QueryDef(self.lower_query(query, &interaction_name))
            }
            ast::InterfaceMember::Fixed(fin) => v2::decl::Kind::FixedDef(self.lower_fixed(fin)),
            // The tombstone stores its ordinal twice — on the `Decl`
            // envelope AND in `Reserved`. The schema cannot enforce the
            // agreement, so the lowering sets both from the one counter.
            ast::InterfaceMember::Reserved(entry) => {
                v2::decl::Kind::ReservedSlot(lower_reserved(entry, ordinal))
            }
            ast::InterfaceMember::Nested(nested) => {
                let target = nested::check_nested_member(self, nested, outer_public)?;
                let span = Span {
                    file: self.file_ids[self.current_file],
                    range: member_name_range(member.name(), member.syntax()),
                };
                self.nested_sites.push((
                    format!("{}.{interaction_name}", self.shape_lock_prefix),
                    span,
                ));
                v2::decl::Kind::NestedMember(nested::lower_nested_member(&target))
            }
        };
        let doc_info = docs::scan(&member.doc_comments());
        let (links, see) = self.doc_links(&doc_info);
        self.deprecated_without_reason(
            &doc_info,
            &interaction_name,
            member_name_range(member.name(), member.syntax()),
        );
        Some(v2::Decl {
            limit: None,
            // A tombstone's `Decl` name stays empty — the retired name lives
            // in `Reserved.name` (typl §7.4).
            name: match member {
                ast::InterfaceMember::Reserved(_) => String::new(),
                _ => member_name(member.name()).unwrap_or_default(),
            },
            visibility: v2::Visibility::Unspecified as i32,
            is_error: false,
            doc: doc_info.doc,
            labels: doc_info.labels,
            deprecated: doc_info.deprecated,
            ordinal,
            kind: Some(kind),
            links,
            see,
            since: doc_info.since,
        })
    }

    // --- service lowering (ridl reference §14.5) ------------------
    //
    // Kept in their own functions so a rebase against a concurrently edited
    // check.rs stays clean: `lower_service` and its two helpers reuse the
    // shared `lower_interaction`/`error` methods but add no shared code.

    /// Lowers one `service` declaration to its IR shape (ridl §14.5): a
    /// global, published declaration of one or more interfaces — either by
    /// naming shapes in a list after `:` (ADR-0015 decision 12) or with one
    /// inline body; never both (decision 14). A service is posture-neutral by
    /// design (§14.5): in rsdl a component offers a service and requires
    /// interfaces (rsdl reference §3.2), and posture derivation is reserved
    /// (rsdl §12), so nothing beyond the shapes lowers here. It is called for a
    /// service with a declared name only; its IR name is the global name, the
    /// package name followed by the declared name. Services always publish
    /// with public visibility — a global contract takes no `internal`
    /// modifier.
    fn lower_service(&mut self, service: &ast::ServiceDef) -> v2::Service {
        let dotted = service.name();
        let name = self.service_global_name(service);
        let doc_info = docs::scan(&service.doc_comments());
        let (links, see) = self.doc_links(&doc_info);
        self.deprecated_without_reason(
            &doc_info,
            &name,
            dotted.as_ref().map_or_else(
                || service.syntax().text_range(),
                |dotted| dotted.syntax().text_range(),
            ),
        );
        // The `:` token discriminates the two forms. A service the parser
        // recovered with neither form reads as an empty inline shape, the
        // reading `SourceFile::shapes` takes too.
        let shapes = if service.colon_token().is_some() {
            self.lower_service_shapes(service)
        } else {
            // The inline shape is the one entry of the list.
            vec![v2::ServiceShape {
                kind: Some(v2::service_shape::Kind::Inline(
                    self.lower_service_inline(service),
                )),
            }]
        };
        v2::Service {
            name,
            visibility: v2::Visibility::Public as i32,
            doc: doc_info.doc,
            labels: doc_info.labels,
            deprecated: doc_info.deprecated,
            shapes,
            links,
            see,
            since: doc_info.since,
        }
    }

    /// Lowers a service's list of interfaces (ADR-0015 decisions 12 to 18, as
    /// amended by the lock design): a set of canonical references, in source
    /// order. An interface's number comes from its unit's `interfaces.lock`
    /// (`Interface.number`), not from its place here, so the list carries no
    /// slot id and no tombstone. Two rules guard the list:
    ///
    /// - **RIDL-145** — the same interface named twice. The second listing is
    ///   dropped, mirroring RIDL-402's first-wins rule; its own code rather
    ///   than RIDL-144 per member, which would bury the mistake under one
    ///   diagnostic per member.
    /// - **RIDL-144** — a member name duplicated across the composed
    ///   interfaces. Flat addressing (decision 16) gives every member the
    ///   address `Name.member`, so two referents for one name cannot be
    ///   expressed.
    fn lower_service_shapes(&mut self, service: &ast::ServiceDef) -> Vec<v2::ServiceShape> {
        // RIDL-145 keys on the canonical reference, so a bare local name and
        // its qualified spelling collide as one interface. The winner's span
        // is kept so the diagnostic can point at it.
        let mut seen: HashMap<String, TextRange> = HashMap::new();
        // RIDL-144: member name → the interface that first contributed it and
        // the list entry that named the interface.
        let mut member_owners: HashMap<String, (String, TextRange)> = HashMap::new();
        let mut shapes = Vec::new();
        for path in service.shapes() {
            let range = path.syntax().text_range();
            let (canonical, symbol) = self.lower_service_ref(&path);
            // First-wins, read-then-write — the RIDL-402 discipline.
            if let Some(first) = seen.get(&canonical).copied() {
                self.duplicate_service_shape(&canonical, range, first);
                continue;
            }
            seen.insert(canonical.clone(), range);
            let shape_name = canonical.rsplit('.').next().unwrap_or(&canonical);
            if let Some(symbol) = &symbol
                && symbol.kind == SymbolKind::Interface
            {
                for member in self.interface_member_names(symbol) {
                    match member_owners.get(&member) {
                        Some((owner, owner_range)) => {
                            let (owner, owner_range) = (owner.clone(), *owner_range);
                            self.duplicate_service_member(
                                &member,
                                shape_name,
                                range,
                                &owner,
                                owner_range,
                            );
                        }
                        None => {
                            member_owners.insert(member, (shape_name.to_string(), range));
                        }
                    }
                }
            }
            shapes.push(v2::ServiceShape {
                kind: Some(v2::service_shape::Kind::InterfaceRef(canonical)),
            });
        }
        shapes
    }

    /// RIDL-145: the same interface named twice in one service (ADR-0015
    /// decision 18). The secondary label points at the listing that wins,
    /// because which of the two survives is the part a reader cannot guess.
    fn duplicate_service_shape(&mut self, canonical: &str, range: TextRange, first: TextRange) {
        self.error_with_label(
            DiagCode::RIDL_145,
            range,
            format!(
                "`{canonical}` is already listed by this service — every member of the two \
                 listings would collide, so this second listing is dropped and holds no slot \
                 of its own (ridl §14.5)"
            ),
            first,
            format!("`{canonical}` is listed here, and this is the listing that is kept"),
        );
    }

    /// RIDL-149 over one union arm name, against the arms already seen.
    ///
    /// A union arm reaches two target namespaces: the Rust backend spells the
    /// variant with `camel_case`, both wire backends claim a symbol with
    /// `snake_case`. The two transforms are incomparable, so the arm is
    /// checked under both and the package is rejected when either collides
    /// (ADR-0016 decision 3 as amended). First wins in each map, so the
    /// secondary label points at the arm that keeps the projected name.
    fn check_arm_projection(
        &mut self,
        name: &str,
        range: TextRange,
        snake_seen: &mut HashMap<String, (String, TextRange)>,
        camel_seen: &mut HashMap<String, (String, TextRange)>,
    ) {
        let snake = snake_case(name);
        let camel = camel_case(name);
        match (
            snake_seen.get(&snake).cloned(),
            camel_seen.get(&camel).cloned(),
        ) {
            // One arm collided with under both transforms: one diagnostic
            // naming both projections.
            (Some((snake_first, first_range)), Some((camel_first, _)))
                if snake_first == camel_first =>
            {
                self.colliding_projected_name(
                    name,
                    &snake_first,
                    &Collision::Both {
                        snake: snake.clone(),
                        camel: camel.clone(),
                    },
                    range,
                    first_range,
                );
            }
            // Otherwise each colliding transform is its own report, because
            // each names a different arm.
            (snake_hit, camel_hit) => {
                if let Some((first, first_range)) = snake_hit {
                    self.colliding_projected_name(
                        name,
                        &first,
                        &Collision::Snake(snake.clone()),
                        range,
                        first_range,
                    );
                }
                if let Some((first, first_range)) = camel_hit {
                    self.colliding_projected_name(
                        name,
                        &first,
                        &Collision::Camel(camel.clone()),
                        range,
                        first_range,
                    );
                }
            }
        }
        snake_seen
            .entry(snake)
            .or_insert_with(|| (name.to_string(), range));
        camel_seen
            .entry(camel)
            .or_insert_with(|| (name.to_string(), range));
    }

    /// RIDL-149 over the type namespace of the package: the generated code of
    /// an open enum `E` carries the Rust type `UnknownE` and the TypeScript
    /// type `EValue`, which hold an undeclared value, so a declaration of
    /// either name in the same package would give a target one identifier
    /// twice. A declaration name is used as declared (ADR-0016), so the
    /// collision is exact. `sites` are the winning declarations with their
    /// file index and name range; `open_enums` are the names of the open
    /// enums among them.
    fn check_unknown_type_names(
        &mut self,
        sites: &[(String, usize, TextRange)],
        open_enums: &HashSet<String>,
    ) {
        for (name, file, range) in sites {
            let (enum_name, spelling, target) = if let Some(rest) = name
                .strip_prefix("Unknown")
                .filter(|rest| open_enums.contains(*rest))
            {
                (rest, "`Unknown` before the enum's name", "PascalCase")
            } else if let Some(rest) = name
                .strip_suffix("Value")
                .filter(|rest| open_enums.contains(*rest))
            {
                (rest, "`Value` after the enum's name", "TypeScript")
            } else {
                continue;
            };
            self.current_file = *file;
            self.error(
                DiagCode::RIDL_149,
                *range,
                format!(
                    "declaration `{name}` has the name of the type the generated code of open \
                     enum `{enum_name}` reserves for an undeclared value ({spelling}), so a \
                     {target} target would carry one identifier twice"
                ),
            );
        }
    }

    /// RIDL-149 over one enum value name, against the values already seen.
    ///
    /// The Rust backend spells the variant with `pascal_case`; proto's
    /// prefixed value is `snake_case` upper-cased. `pascal_case` is a function
    /// of `snake_case`'s output, so every pair that collides under
    /// `snake_case` collides here too, and one key covers both targets
    /// (ADR-0016, 2026-09-26 amendment). First wins, so the secondary label
    /// points at the value that keeps the projected name.
    fn check_enum_value_projection(
        &mut self,
        name: &str,
        range: TextRange,
        pascal_seen: &mut HashMap<String, (String, TextRange)>,
    ) {
        let pascal = pascal_case(name);
        if let Some((first, first_range)) = pascal_seen.get(&pascal).cloned() {
            self.colliding_projected_name(
                name,
                &first,
                &Collision::Pascal(pascal.clone()),
                range,
                first_range,
            );
        }
        pascal_seen
            .entry(pascal)
            .or_insert_with(|| (name.to_string(), range));
    }

    /// RIDL-149: two names in one scope that collide after a pinned name
    /// transform (ADR-0016 decision 3, as amended). Shared by the
    /// interface-member, parameter, struct-field, tuple-member, union-arm and
    /// enum-value checks — one rule over six namespaces.
    ///
    /// The message names the transform that actually collided. It used to
    /// state `snake_case` for every input, which stopped being true when
    /// union arms joined: they project through both transforms, and the two
    /// collision sets are incomparable (`XY` and `x_y` collide under
    /// `camel_case` only). The distinction is worth stating rather than
    /// blurring, because the consequences differ — a `camel_case` collision
    /// gives one Rust enum two variants of one name, a `snake_case` one is
    /// refused by both wire backends.
    fn colliding_projected_name(
        &mut self,
        name: &str,
        first: &str,
        collision: &Collision,
        range: TextRange,
        first_range: TextRange,
    ) {
        let (cause, label) = match collision {
            Collision::Snake(projected) => (
                format!(
                    "`{projected}` under the snake_case name transform, so a target \
                     whose namespace is snake_case would carry one identifier twice"
                ),
                format!("`{first}` becomes `{projected}` here"),
            ),
            Collision::Camel(projected) => (
                format!(
                    "`{projected}` under the camel_case name transform, so a target \
                     whose namespace is CamelCase would carry one identifier twice"
                ),
                format!("`{first}` becomes `{projected}` here"),
            ),
            Collision::Pascal(projected) => (
                format!(
                    "`{projected}` under the pascal_case name transform, so a target \
                     whose namespace is PascalCase would carry one identifier twice"
                ),
                format!("`{first}` becomes `{projected}` here"),
            ),
            Collision::Both { snake, camel } => (
                format!(
                    "`{snake}` under the snake_case name transform and `{camel}` \
                     under the camel_case one, so a target whose namespace is \
                     snake_case and a target whose namespace is CamelCase would \
                     each carry one identifier twice"
                ),
                format!("`{first}` becomes `{snake}` and `{camel}` here"),
            ),
        };
        self.error_with_label(
            DiagCode::RIDL_149,
            range,
            format!(
                "`{name}` and `{first}` both become {cause}. Rename one of them \
                 (ridl §16.4; ADR-0016 decision 3)"
            ),
            first_range,
            label,
        );
    }

    /// RIDL-144: a member name duplicated across a service's interfaces
    /// (ADR-0015 decisions 16 and 18). Addressing is flat — `Name.member`
    /// — so one member name cannot have two referents; two independently
    /// written interfaces that share a member name cannot be composed into
    /// one service without renaming one of them.
    fn duplicate_service_member(
        &mut self,
        member: &str,
        shape: &str,
        range: TextRange,
        owner: &str,
        owner_range: TextRange,
    ) {
        self.error_with_label(
            DiagCode::RIDL_144,
            range,
            format!(
                "`{shape}` declares `{member}`, which `{owner}` already contributes — members \
                 are addressed `Name.member`, so one name cannot have two referents. Rename \
                 the member in one of the two interfaces (ridl §14.5)"
            ),
            owner_range,
            format!("`{owner}`, listed here, contributes `{member}`"),
        );
    }

    /// The live member names of the interface `symbol` points at, read from
    /// its defining file — the checked package's own or an imported one.
    /// `reserved` tombstones inside the body hold ordinals, not addresses, so
    /// they do not count against flat addressing (ADR-0015 decision 16), and
    /// a name the body declares twice counts once: the duplicate is RIDL-402
    /// in the interface's own package and only its first-wins survivor
    /// lowers, so reading the raw AST members here made an interface draw a
    /// RIDL-144 collision against itself. A symbol whose definition cannot
    /// be found reads as empty.
    fn interface_member_names(&self, symbol: &Symbol) -> Vec<String> {
        let source = source_file(self.db, symbol.file);
        let Some(interface) = source
            .interfaces()
            .find(|def| name_range(def) == symbol.range)
        else {
            return Vec::new();
        };
        let mut survivors = HashSet::new();
        interface
            .members()
            .filter(|member| !matches!(member, ast::InterfaceMember::Reserved(_)))
            .filter_map(|member| member_name(member.name()))
            .filter(|name| survivors.insert(name.clone()))
            .collect()
    }

    /// The global name of a service: the checked package's name followed by
    /// the declared name, joined by `.` (ADR-0034 decision 1).
    fn service_global_name(&self, service: &ast::ServiceDef) -> String {
        service
            .declared_name()
            .map(|declared| format!("{}.{}", self.package_name, declared.text()))
            .unwrap_or_default()
    }

    /// Whether `service` is the declaration the resolver bound its declared
    /// name to — the first of the package's declarations of that name. A
    /// losing duplicate was reported as TYPL-009 and does not lower.
    pub(crate) fn is_winning_service(&self, file: InputFile, service: &ast::ServiceDef) -> bool {
        let Some(declared) = service.declared_name() else {
            return false;
        };
        self.resolution
            .symbols
            .get(declared.text())
            .is_some_and(|symbol| {
                symbol.package == self.package_name
                    && symbol.file == file
                    && symbol.range == declared.text_range()
            })
    }

    /// The name RIDL-142 suggests for each old-form service of the package,
    /// keyed by the file index and the start of the written name. A name is
    /// taken when the package binds it (a declaration, an import, or a
    /// `ridl.std` name). The declarations are read in the package's file order
    /// and in source order within a file; a suggestion is also taken when an
    /// earlier old-form declaration was given it, because a declaration that
    /// draws RIDL-142 binds nothing (ADR-0034 decision 5).
    fn suggest_old_service_names(
        &self,
        files: &[InputFile],
    ) -> HashMap<(usize, rowan::TextSize), String> {
        let mut suggestions = HashMap::new();
        let mut given: HashSet<String> = HashSet::new();
        // The resolver binds vocabulary only, so the rsdl declarations of the
        // package (components, systems, distributions, deployments) are read
        // off the top-level `Name` nodes of every file of the package.
        let declared: HashSet<String> = files
            .iter()
            .flat_map(|file| {
                source_file(self.db, *file)
                    .syntax()
                    .children()
                    .filter(|node| node.kind() != SyntaxKind::ServiceDef)
                    .filter_map(|node| {
                        node.children()
                            .find(|child| child.kind() == SyntaxKind::Name)
                            .map(|name| significant_text(&name))
                    })
                    .collect::<Vec<_>>()
            })
            .collect();
        for (index, file) in files.iter().enumerate() {
            for service in source_file(self.db, *file).services() {
                let Some(dotted) = service.name() else {
                    continue;
                };
                if service.declared_name().is_some() {
                    continue;
                }
                let written = significant_text(dotted.syntax());
                if written.is_empty() {
                    continue;
                }
                // A name is taken when the package already binds it: its own
                // declarations, its imports (by alias or imported name) and the
                // `ridl.std` names every package sees without an import.
                let suggested = suggested_service_name(&self.package_name, &written, &|name| {
                    given.contains(name)
                        || declared.contains(name)
                        || self.resolution.symbols.contains_key(name)
                });
                given.insert(suggested.clone());
                suggestions.insert((index, dotted.syntax().text_range().start()), suggested);
            }
        }
        suggestions
    }

    /// RIDL-142 for a service whose name is not one `CamelCase` identifier
    /// (ridl §14.5), with the suggested name as a fix-it.
    fn report_old_service_name(&mut self, service: &ast::ServiceDef, suggested: &str) {
        let Some(dotted) = service.name() else {
            return;
        };
        let written = significant_text(dotted.syntax());
        let range = dotted.syntax().text_range();
        let file = self.file_ids[self.current_file];
        let package = self.package_name.clone();
        self.diagnostics.push(Diagnostic {
            code: DiagCode::RIDL_142,
            severity: Severity::Error,
            message: format!(
                "`{written}` is not a service name: a service is declared with one CamelCase \
                 name, and its global name is its package followed by that name — write \
                 `service {suggested}` (global name `{package}.{suggested}`) (ridl §14.5)"
            ),
            primary: Span { file, range },
            labels: Vec::new(),
            fixits: vec![FixIt {
                span: Span { file, range },
                replacement: suggested.to_string(),
                label: format!("rename the service to `{suggested}`"),
            }],
        });
    }

    /// Resolves one shape of a service's list (ridl §14.5). The reference
    /// must name an `interface`; a type, constant, or unknown name is RIDL-141
    /// (§16.4), reported against this list element (ADR-0015 decision 18).
    /// Returns the canonical reference for the IR — bare same-package, fully
    /// qualified cross-package — resolved through the package's imports, plus
    /// the resolved symbol where one exists, for the RIDL-144 member walk.
    fn lower_service_ref(&mut self, path: &ast::PathType) -> (String, Option<Symbol>) {
        let written = significant_text(path.syntax());
        let range = path.syntax().text_range();
        match self.lookup_path(path) {
            Some(symbol) if symbol.kind == SymbolKind::Interface => {
                (self.canonical_ref(&symbol), Some(symbol))
            }
            Some(symbol) => {
                self.error(
                    DiagCode::RIDL_141,
                    range,
                    format!(
                        "`{written}` is not an interface, and a service publishes an interface — \
                         name the interface that carries these interactions, or give the service \
                         an inline `{{ … }}` body of its own (ridl §14.5)"
                    ),
                );
                (self.canonical_ref(&symbol), Some(symbol))
            }
            None => {
                self.error(
                    DiagCode::RIDL_141,
                    range,
                    format!(
                        "`{written}` does not resolve to anything this package can see, and a \
                         service publishes an interface — declare or import the interface, or \
                         give the service an inline `{{ … }}` body of its own (ridl §14.5)"
                    ),
                );
                (written, None)
            }
        }
    }

    /// Lowers a service's inline shape to an anonymous `Interface` whose
    /// `name` is empty (ridl §14.5). Runs the same structural pass an
    /// interface body does — RIDL-401 (an interaction re-declaring a
    /// `reserved` name) and RIDL-402 (a duplicate interaction name,
    /// first-wins) — on the inline body's own §11 ordinal sequence, and
    /// RIDL-107 for a stray typl declaration inside the body.
    fn lower_service_inline(&mut self, service: &ast::ServiceDef) -> v2::Interface {
        // RIDL-107 for a stray typl declaration in this body is the parser's —
        // see [`Checker::lower_interface`].

        // An inline shape has no name of its own, so its observer stubs are
        // scoped to the service's global name. A service takes no
        // `internal` modifier (ridl §14.5), so its shape is always public.
        self.interface_internal = false;
        self.interface_name = self.service_global_name(service);
        self.shape_lock_prefix = format!("service:{}", self.interface_name);
        // An inline shape IS an interface shape (ridl §14.5), so a `require`
        // on one of its interactions reads its own signals exactly as it does
        // inside an `interface` body (ridl §13) — the same pre-pass.
        self.interface_signals = service
            .inline_members()
            .filter_map(|member| match member {
                ast::InterfaceMember::Signal(signal) => {
                    let name = member_name(signal.name())?;
                    let payload = signal.payload()?;
                    Some((name, self.expr_type_of_field_type(&payload)))
                }
                _ => None,
            })
            .collect();

        let reserved = self.reserved_slots(service.inline_members());

        // The winner's span is kept so RIDL-402 can point at it.
        let mut seen: HashMap<String, TextRange> = HashMap::new();
        // RIDL-149: two member names that collide after the pinned name
        // transform (ADR-0016 decision 3) — see [`Checker::lower_interface`].
        // An inline shape is an interface shape (ridl §14.5), so the same
        // check applies to its members.
        let mut projected: HashMap<String, (String, TextRange)> = HashMap::new();
        let mut interactions = Vec::new();
        let mut ordinal = 0u32;
        for member in service.inline_members() {
            if !matches!(member, ast::InterfaceMember::Reserved(_)) {
                // The nameless-member rule of the `interface` loop above,
                // kept behaviorally identical: the slot is consumed, the
                // member does not lower, and the parser owns the diagnostic.
                let Some(name) = member_name(member.name()) else {
                    ordinal += 1;
                    continue;
                };
                let range = member_name_range(member.name(), member.syntax());
                if let Some(tombstone) = reserved.get(&name).copied() {
                    self.redeclared_reserved(&name, range, tombstone);
                }
                // First-wins, read-then-write — see [`Checker::lower_interface`].
                if let Some(first) = seen.get(&name).copied() {
                    self.duplicate_interaction(&name, range, first);
                    continue;
                }
                // The offender still lowers and holds its ordinal — see
                // [`Checker::lower_interface`].
                let projection = snake_case(&name);
                if let Some((first_name, first)) = projected.get(&projection).cloned() {
                    self.colliding_projected_name(
                        &name,
                        &first_name,
                        &Collision::Snake(projection),
                        range,
                        first,
                    );
                } else {
                    projected.insert(projection, (name.clone(), range));
                }
                seen.insert(name, range);
            }
            ordinal += 1;
            interactions.extend(self.lower_interaction(&member, ordinal, true));
        }

        self.interface_signals.clear();
        self.interface_name.clear();
        self.shape_lock_prefix.clear();

        v2::Interface {
            name: String::new(),
            visibility: v2::Visibility::Unspecified as i32,
            doc: String::new(),
            labels: Vec::new(),
            deprecated: None,
            interactions,
            // The inline shape is numbered under its service's `service:` key
            // (lock design §3); the fold that reads the lock sets both.
            number: 0,
            provisional: false,
            links: Vec::new(),
            see: Vec::new(),
            since: Vec::new(),
        }
    }

    /// `signal Name : type_ref init_value? timing?` (ridl §4.1, Appendix C).
    fn lower_signal(&mut self, signal: &ast::SignalDef) -> v2::SignalDef {
        let mut payload = String::new();
        let mut declared_init = None;
        let mut init = None;
        match signal.payload() {
            Some(ast::FieldType::Path(path)) => match self.resolve_type_path(&path) {
                PathTarget::Symbol(symbol) => {
                    payload = self.canonical_ref(&symbol);
                    match signal.init_value() {
                        // RIDL-110 validates the override's kind, scalar
                        // constraints, or enum membership before lowering.
                        Some(init_value) => {
                            let parts = self.payload_scalar_parts(&symbol);
                            (declared_init, init) = self.lower_declared_init(
                                Some(init_value),
                                &parts,
                                &self.symbol_init_target(&symbol),
                                Some(&symbol),
                                DiagCode::RIDL_110,
                            );
                        }
                        // RIDL-109: no override, so the payload type's own
                        // init must derive (typl §5.8 through ridl §4.4);
                        // the derived value rides along either way.
                        None => {
                            let derived = self.named_type_init(&symbol);
                            if !derived.derivable {
                                self.error(
                                    DiagCode::RIDL_109,
                                    path.syntax().text_range(),
                                    format!(
                                        "signal payload type `{}` has no derivable init value and no `= value` override",
                                        symbol.name
                                    ),
                                );
                            }
                            init = Some(derived);
                        }
                    }
                }
                // Unresolved: already reported; the written text is carried
                // for honest lowering.
                PathTarget::Unresolved(written) => payload = written,
            },
            Some(other) => self.error(
                DiagCode::FORM_102,
                other.syntax().text_range(),
                "signal payload must be a named type".to_string(),
            ),
            // A stream payload (RIDL-201, `check_stream_positions`) or a
            // parse error already reported.
            None => {}
        }
        self.check_member_attrs(signal.syntax(), MemberKind::Signal);
        let timing = self.resolve_member_timing(
            signal.timing(),
            member_name_range(signal.name(), signal.syntax()),
            timing::InteractionKind::Signal,
        );
        v2::SignalDef {
            payload,
            declared_init,
            init,
            timing,
            // Every spelling the toolchain reads today lowers to dispatch and
            // no shape (ADR-0012 decision 6, as amended on 2026-10-11).
            family: v2::Family::Dispatch as i32,
        }
    }

    /// `event Name : type_ref timing?` (ridl §5.1, Appendix C).
    fn lower_event(&mut self, event: &ast::EventDef) -> v2::EventDef {
        let mut payload = String::new();
        match event.payload() {
            Some(ast::FieldType::Path(path)) => match self.resolve_type_path(&path) {
                PathTarget::Symbol(symbol) => payload = self.canonical_ref(&symbol),
                PathTarget::Unresolved(written) => payload = written,
            },
            Some(other) => self.error(
                DiagCode::FORM_102,
                other.syntax().text_range(),
                "event payload must be a named type".to_string(),
            ),
            None => {}
        }
        // Events carry no init — occurrences are not state (§4.4/§5.1); the
        // grammar has no such production, so FORM-102 with a pointed message.
        if let Some(init) = init_value_child(event.syntax()) {
            self.error(
                DiagCode::FORM_102,
                init.syntax().text_range(),
                "init value not valid on event".to_string(),
            );
        }
        self.check_member_attrs(event.syntax(), MemberKind::Event);
        let timing = self.resolve_member_timing(
            event.timing(),
            member_name_range(event.name(), event.syntax()),
            timing::InteractionKind::Event,
        );
        v2::EventDef {
            payload,
            timing,
            family: v2::Family::Dispatch as i32,
        }
    }

    /// Resolves one interaction's timing to its IR `Timing` (ridl §9, ADR-0008
    /// decision 12, ADR-0015 decisions 2–6): parses and validates the `@`
    /// annotation or applies the package default for `kind`, accumulating the
    /// RIDL-10x and RIDL-112 diagnostics [`timing::resolve_timing`] returns.
    /// Always `Some` for a signal, an event, a command and a query: an RPC
    /// with no written response bound takes it from the command or query
    /// default (ridl §9.3). `None` for `fixed`, which carries no timing.
    fn resolve_member_timing(
        &mut self,
        annot: Option<ast::Timing>,
        anchor: TextRange,
        kind: timing::InteractionKind,
    ) -> Option<v2::Timing> {
        let file = self.file_ids[self.current_file];
        // `Fixed` carries no timing, so the default it is handed is never read.
        let default = match kind {
            timing::InteractionKind::Command => &self.default_command_timing,
            timing::InteractionKind::Query => &self.default_query_timing,
            timing::InteractionKind::Signal
            | timing::InteractionKind::Event
            | timing::InteractionKind::Fixed => &self.default_timing,
        };
        let (spec, diags) = timing::resolve_timing(annot.as_ref(), kind, default, file, anchor);
        self.diagnostics.extend(diags);
        spec.map(lower_timing_spec)
    }

    // --- the contract environment -----------------------------------------

    /// The contract-expression type of a declared type reference, resolved in
    /// `resolution`'s view. A declaration outside the five expr-core domains
    /// (§5.1) — a struct, a union, an enumset, a string- or bytes-backed type,
    /// a name that does not resolve — is [`ExprType::Unsupported`] carrying
    /// what it is, so a contract naming it reports the real form rather than
    /// claiming the name is unknown. Silent: each of these paths is resolved
    /// and reported by the surrounding lowering already.
    fn expr_type_of_path_in(&self, resolution: &Resolution, path: &ast::PathType) -> ExprType {
        let written = significant_text(path.syntax());
        let Some(symbol) = self.lookup_path_in(resolution, path) else {
            return ExprType::Unsupported(written);
        };
        match symbol.kind {
            SymbolKind::Enum => ExprType::EnumType(expr::qualified_ref(&symbol)),
            SymbolKind::Type => {
                let reference = expr::qualified_ref(&symbol);
                // The one duration-domain inhabitant (expr-core §5.1); its
                // `ms` backing would otherwise read as an ordinary numeric.
                if reference == "ridl.std.Duration" {
                    return ExprType::Duration;
                }
                let Some(Definition::Type(decl)) = self.find_definition(&symbol) else {
                    return ExprType::Unsupported(reference);
                };
                match backing_class(decl.backing()) {
                    BackingClass::Integer => {
                        ExprType::Numeric(reference, expr::NumericBacking::Integer)
                    }
                    BackingClass::Float => {
                        ExprType::Numeric(reference, expr::NumericBacking::Float)
                    }
                    BackingClass::Boolean => ExprType::Boolean,
                    BackingClass::Str | BackingClass::Bytes | BackingClass::Unknown => {
                        ExprType::Unsupported(reference)
                    }
                }
            }
            _ => ExprType::Unsupported(expr::qualified_ref(&symbol)),
        }
    }

    /// The same, resolved in the checked package's own view.
    fn expr_type_of_path(&self, path: &ast::PathType) -> ExprType {
        self.expr_type_of_path_in(&self.resolution, path)
    }

    fn expr_type_of_field_type(&self, field_type: &ast::FieldType) -> ExprType {
        match field_type {
            ast::FieldType::Path(path) => self.expr_type_of_path(path),
            ast::FieldType::Primitive(node) => {
                ExprType::Unsupported(significant_text(node.syntax()))
            }
            ast::FieldType::Tuple(_) => ExprType::Unsupported("a tuple".to_string()),
            ast::FieldType::Array(_) => ExprType::Unsupported("an array".to_string()),
            ast::FieldType::Map(_) => ExprType::Unsupported("a map".to_string()),
            ast::FieldType::Optional(_) => ExprType::Unsupported("an optional".to_string()),
        }
    }

    /// The typed parameter environment of an interaction (expr-core §6 item 1).
    /// Every named parameter is present: one whose type is outside the subset
    /// domains carries [`ExprType::Unsupported`], so naming it is RIDL-306 with
    /// a message about its type and not about resolution.
    fn param_expr_types(&self, params: Option<&ast::ParamList>) -> Vec<(String, ExprType)> {
        let Some(params) = params else {
            return Vec::new();
        };
        params
            .params()
            .filter_map(|param| {
                let name = member_name(param.name())?;
                let declared = match param.param_type()? {
                    ast::ParamType::Field(field_type) => self.expr_type_of_field_type(&field_type),
                    ast::ParamType::Stream(_) => ExprType::Unsupported("a stream".to_string()),
                };
                Some((name, declared))
            })
            .collect()
    }

    /// The type of `result` in an `ensure` (expr-core §6 item 2): the named
    /// return type, the named-field tuple, or the success arm of an inline
    /// fallible return — an `ensure` observes the value the query returned.
    /// A return shape outside the subset domains carries
    /// [`ExprType::Unsupported`].
    fn result_expr_type(&self, return_type: &ast::ReturnType) -> ExprType {
        if let Some(tuple) = return_type.tuple_type() {
            let fields: Vec<(String, Option<ExprType>)> = tuple
                .fields()
                .filter_map(|field| {
                    let name = member_name(field.name())?;
                    Some((
                        name,
                        field
                            .field_type()
                            .map(|found| self.expr_type_of_field_type(&found)),
                    ))
                })
                .collect();
            if fields.is_empty() {
                return ExprType::Unsupported("an empty tuple".to_string());
            }
            return ExprType::tuple(&fields);
        }
        if let Some(fallible) = return_type.fallible_type() {
            return match fallible.ok() {
                Some(ok) => self.expr_type_of_path(&ok),
                None => ExprType::Unsupported("a fallible return".to_string()),
            };
        }
        if return_type.stream_type().is_some() {
            return ExprType::Unsupported("a stream".to_string());
        }
        match return_type.type_ref() {
            Some(path) => self.expr_type_of_path(&path),
            None => ExprType::Unsupported("an unknown return type".to_string()),
        }
    }

    /// The resolved package-level vocabulary a contract may name (expr-core §6
    /// items 4 and 5): every constant with the type of its declared value, and
    /// every enum with its member list.
    ///
    /// Each declaration is resolved in **its own** package's view: a constant
    /// imported from another package names its type there, and the checked
    /// package need not import that type to compare against the constant.
    fn build_contract_vocabulary(&self) -> expr::ContractVocabulary {
        let mut vocabulary = expr::ContractVocabulary::default();
        for (bound, symbol) in &self.resolution.symbols {
            match symbol.kind {
                SymbolKind::Const => {
                    let mut visiting = HashSet::new();
                    let ty = self.const_expr_type(symbol, &mut visiting);
                    // Only ridl.std.Duration is in the duration domain. Its
                    // declared unit is ms. Check the exact value at a read,
                    // after parameter and signal shadowing (ridl §2.1).
                    if ty == ExprType::Duration
                        && let Some(ConstValue::Number(ms)) =
                            const_value(self.db, self.ws, self.std, &self.resolution, bound)
                        && timing::exceeds_max_duration(&ExactValue(
                            ms.0 * num_bigint::BigInt::from(1_000),
                        ))
                    {
                        vocabulary.oversized_durations.insert(bound.clone());
                    }
                    vocabulary.consts.insert(bound.clone(), ty);
                }
                SymbolKind::Enum => {
                    let Some(Definition::Enum(decl)) = self.find_definition(symbol) else {
                        continue;
                    };
                    vocabulary.enums.insert(
                        bound.clone(),
                        expr::EnumDecl {
                            reference: expr::qualified_ref(symbol),
                            members: decl
                                .values()
                                .filter_map(|value| member_name(value.name()))
                                .collect(),
                        },
                    );
                }
                _ => {}
            }
        }
        vocabulary
    }

    /// The type of a constant's value: its declared type when annotated,
    /// otherwise the type of the literal it holds. A `const = const` chain is
    /// followed to its root, guarded against cycles by `visiting`.
    fn const_expr_type(
        &self,
        symbol: &Symbol,
        visiting: &mut HashSet<(String, String)>,
    ) -> ExprType {
        let unknown = || ExprType::Unsupported("an unresolved constant".to_string());
        if !visiting.insert((symbol.package.clone(), symbol.name.clone())) {
            return unknown();
        }
        let Some(Definition::Const(decl)) = self.find_definition(symbol) else {
            return unknown();
        };
        let Some(package) = self.package_handle(&symbol.package) else {
            return unknown();
        };
        let resolution = resolve_package(self.db, self.ws, package, self.std);
        // The declared type wins — it is what makes `MAX_SPEED` a `Speed` and
        // not a bare literal (expr-core §9, typl §5.7).
        if let Some(type_ref) = decl.type_ref() {
            let written = significant_text(type_ref.syntax());
            if !matches!(written.as_str(), "integer" | "float" | "boolean") {
                return self.expr_type_of_path_in(&resolution, &type_ref);
            }
            // The declaration of a bare-typed constant whose value is not of
            // that primitive is TYPL-108. A clause that reads it is refused
            // too: it is in a domain only when its chain ends in a value of
            // that primitive. Otherwise it stays outside the domains, under
            // the written primitive.
            let mut seen = HashSet::new();
            let value =
                const_value_of_symbol(self.db, self.ws, self.std, symbol.clone(), &mut seen);
            // A bare numeric primitive names no declaration. Its reference is
            // the primitive itself, so it unifies with literals and with
            // values of the same primitive, never with a named type
            // (expr-core §5.2).
            return match (written.as_str(), value) {
                ("boolean", Some(ConstValue::Bool(_))) => ExprType::Boolean,
                ("float", Some(ConstValue::Number(_))) => {
                    ExprType::Numeric(written, expr::NumericBacking::Float)
                }
                ("integer", Some(ConstValue::Number(value))) if value.0.is_integer() => {
                    ExprType::Numeric(written, expr::NumericBacking::Integer)
                }
                _ => self.expr_type_of_path_in(&resolution, &type_ref),
            };
        }
        let Some(literal) = decl.value() else {
            return unknown();
        };
        match literal_kind(&literal) {
            // An unannotated numeric constant is a bare literal, which unifies
            // with any numeric operand (expr-core §5.2). Its backing follows
            // the written form, the same rule the literal itself follows.
            LitKind::Number { .. } => ExprType::Numeric(
                String::new(),
                if literal.float_number_token().is_some() {
                    expr::NumericBacking::Float
                } else {
                    expr::NumericBacking::Integer
                },
            ),
            LitKind::Bool(_) => ExprType::Boolean,
            LitKind::Str(_) => ExprType::Unsupported("a string constant".to_string()),
            LitKind::Regex(_) => ExprType::Unsupported("a regex constant".to_string()),
            LitKind::Reference(reference) => match resolution.symbols.get(&reference.name) {
                Some(target) if target.kind == SymbolKind::Const => {
                    self.const_expr_type(&target.clone(), visiting)
                }
                _ => unknown(),
            },
            LitKind::Malformed => unknown(),
        }
    }

    /// Type-checks and lowers the `require`/`ensure` predicates of an
    /// interaction's attribute block (ridl §13, expr-core specification).
    ///
    /// Every clause the task 5 placement rules admit is checked against the
    /// guaranteed subset ([`expr::check_contract_expr`]) — RIDL-306 for a form
    /// outside it, RIDL-305 for an `ensure` that reads no `result` — and
    /// lowers its canonical one-line rendering as `Contract.source`
    /// (ADR-0008 decision 14). The scope shape is the ridl §13 table: a
    /// `require` reads the parameters and the interface's own signals; an
    /// `ensure` reads `result` and the parameters.
    ///
    /// `allow_ensure` is false on a command, where `ensure` is RIDL-302
    /// (already reported) and the `CommandDef` proto admits `require` only;
    /// the misplaced clause lowers nothing and is not type-checked. Flag and
    /// assignment attributes carry no predicate and are skipped (their
    /// diagnostics come from [`Checker::check_member_attrs`]). A clause the
    /// parser truncated at its expression height bound — FORM-102, with an
    /// `ErrorNode` inside the attribute — is skipped too: it is not checked,
    /// not lowered, and takes no observer id index.
    ///
    /// Every lowered clause is also an **observer stub**: the reads it
    /// resolves ([`expr::collect_refs`]) — signals as canonical
    /// `Interface.signalName`, parameters by name, `result` as a flag — plus
    /// `observer_id`, the handle that observer tooling, which does not exist
    /// yet, is expected to address a single clause by.
    ///
    /// The id is `"{Interface}.{interaction}.{require|ensure}[{i}]"`, and its
    /// guarantee is precisely **positional**: `i` counts the interaction's
    /// clauses **of that kind** from 0, so appending a clause of either kind
    /// never renumbers an existing one. Removing a clause does renumber the
    /// survivors of its kind — a known limitation, recorded against ADR-0008
    /// (a tombstone or explicit-index mechanism).
    fn lower_contracts(
        &mut self,
        node: &ridl_syntax::SyntaxNode,
        interaction: &str,
        allow_ensure: bool,
        params: &[(String, ExprType)],
        result: Option<ExprType>,
    ) -> Vec<v2::Contract> {
        let Some(block) = node.children().find_map(ast::AttrBlock::cast) else {
            return Vec::new();
        };
        let signals = self.interface_signals.clone();
        let interface = self.interface_name.clone();
        // One counter per clause kind — the observer id numbers within its
        // kind, never across the two.
        let mut requires = 0usize;
        let mut ensures = 0usize;
        // The package vocabulary is resolved once per package and moved out of
        // `self` for the duration of the walk, which needs `&mut self` for the
        // diagnostics.
        let vocabulary = match self.contract_vocabulary.take() {
            Some(built) => built,
            None => self.build_contract_vocabulary(),
        };
        let mut contracts = Vec::new();
        for attribute in block.attributes() {
            let Some(predicate) = attribute.predicate_kind() else {
                continue;
            };
            let kind = match predicate {
                ast::PredicateKind::Require => v2::ContractKind::Require,
                ast::PredicateKind::Ensure if allow_ensure => v2::ContractKind::Ensure,
                ast::PredicateKind::Ensure => continue,
            };
            // An empty predicate is a parse error; nothing is lowered for it.
            let Some(clause) = attribute.expr() else {
                continue;
            };
            // A clause the parser refused past its height bound holds the
            // tokens past the limit flat in an ErrorNode (FORM-102), so the
            // tree is not the expression the author wrote. Checking it would
            // report a false RIDL-306 on the truncated prefix; the parse
            // error is the whole diagnosis (driftsys/ridl#346).
            if attribute
                .syntax()
                .descendants()
                .any(|node| node.kind() == SyntaxKind::ErrorNode)
            {
                continue;
            }
            let scope = match predicate {
                ast::PredicateKind::Require => ContractScope {
                    params,
                    result: None,
                    signals: &signals,
                    vocabulary: &vocabulary,
                    resolution: &self.resolution,
                },
                ast::PredicateKind::Ensure => ContractScope {
                    params,
                    result: result.clone(),
                    signals: &[],
                    vocabulary: &vocabulary,
                    resolution: &self.resolution,
                },
            };
            let (_, diagnostics) = expr::check_contract_expr(&clause, &scope);
            let refs = expr::collect_refs(&clause, &scope);
            // The subset checker sees one expression and not its file, so the
            // file id is stamped here.
            let file = self.file_ids[self.current_file];
            self.diagnostics
                .extend(diagnostics.into_iter().map(|mut diagnostic| {
                    diagnostic.primary.file = file;
                    diagnostic
                }));
            self.check_clause_exposure(&clause, &refs);
            // `kind` is one of the two predicates matched above, never
            // `Unspecified`.
            let (kind_text, index) = match kind {
                v2::ContractKind::Ensure => ("ensure", &mut ensures),
                _ => ("require", &mut requires),
            };
            let observer_id = format!("{interface}.{interaction}.{kind_text}[{index}]");
            *index += 1;
            let (source, tree) = expr::lower(&clause, &refs, &self.resolution);
            contracts.push(v2::Contract {
                kind: kind as i32,
                source,
                tree: Some(tree),
                signal_refs: refs
                    .signals
                    .iter()
                    .map(|signal| format!("{interface}.{signal}"))
                    .collect(),
                param_refs: refs.params,
                uses_result: refs.uses_result,
                observer_id,
            });
        }
        self.contract_vocabulary = Some(vocabulary);
        contracts
    }

    /// TYPL-005 over one contract clause: the fourth exposure family, split off
    /// from [`Checker::report_exposures`] because it is the one that cannot be
    /// decided from the syntax alone.
    ///
    /// A clause is published verbatim — IR v2 carries its canonical source text
    /// (ADR-0008 decision 14) and both backends emit that text as data — so a
    /// package declaration it names that an importer cannot resolve leaks
    /// exactly as a payload type does. Which names reach the package vocabulary
    /// at all is a scope question: parameters, `result` and the interface's own
    /// signals bind ahead of it, and the two clause kinds do not bind the same
    /// set (an `ensure` sees no signals, ridl §13). `refs` is therefore taken
    /// from [`expr::collect_refs`] against the very scope
    /// [`expr::check_contract_expr`] was just run with, rather than
    /// re-derived here. `clause_binding` in `ridl-lsp/src/nav.rs` has to follow
    /// the same binding order.
    fn check_clause_exposure(&mut self, clause: &ast::Expr, refs: &expr::ExprRefs) {
        // An `internal` interface's clauses expose nothing; an inline service
        // shape is always public (ridl §14.5), which is what
        // `interface_internal` records for it.
        if self.interface_internal {
            return;
        }
        let decl_name = self.interface_name.clone();
        // A constant is a read; an enum type is named as the head of an
        // `Enum.MEMBER` access. Nothing else in the guaranteed subset names a
        // package declaration (expr-core §6).
        let named: Vec<(&str, &String)> = refs
            .consts
            .iter()
            .map(|name| ("constant", name))
            .chain(refs.enum_types.iter().map(|name| ("type", name)))
            .collect();
        let exposed: Vec<(&'static str, String, TextRange)> = named
            .into_iter()
            .filter_map(|(noun, name)| {
                let symbol = self.resolution.symbols.get(name)?;
                if !symbol.internal || symbol.package != self.package_name {
                    return None;
                }
                let noun = match symbol.kind {
                    SymbolKind::Const => "constant",
                    _ => noun,
                };
                Some((noun, symbol.name.clone(), clause_ref_range(clause, name)?))
            })
            .collect();
        for (noun, name, range) in exposed {
            self.report_exposure(DiagCode::TYPL_005, range, noun, &name, &decl_name);
        }
    }

    /// `command Name '(' params ')' attr_block?` (ridl §6.1, Appendix C).
    fn lower_command(&mut self, command: &ast::CommandDef, name: &str) -> v2::CommandDef {
        // RIDL-104: a command always returns `()` — the erroneous return
        // shape is reported and not lowered (a `CommandDef` has no return
        // field to carry it).
        if let Some(return_type) = command.return_type() {
            self.error(
                DiagCode::RIDL_104,
                return_type.syntax().text_range(),
                "return type on command — a command always returns `()`; use `query` for a result"
                    .to_string(),
            );
        }
        let params = command
            .params()
            .map(|params| self.lower_params(&params, "command"))
            .unwrap_or_default();
        self.check_member_attrs(command.syntax(), MemberKind::Command);
        let param_types = self.param_expr_types(command.params().as_ref());
        let contracts = self.lower_contracts(command.syntax(), name, false, &param_types, None);
        // The RPC bounds (ridl §9, ADR-0015 decisions 2–4): the range form
        // resolves through the same pass as a signal's, and an undeclared
        // response bound takes the command default — warned (RIDL-112).
        let timing = self.resolve_member_timing(
            command.timing(),
            member_name_range(command.name(), command.syntax()),
            timing::InteractionKind::Command,
        );
        v2::CommandDef {
            params,
            contracts,
            timing,
            family: v2::Family::Dispatch as i32,
            shape: v2::Shape::None as i32,
        }
    }

    /// `query Name '(' params ')' ':' return_type attr_block?` (ridl §7.1,
    /// Appendix C; inline `T | E` per general form §6.1, ADR-0008 decision 1).
    fn lower_query(&mut self, query: &ast::QueryDef, name: &str) -> v2::QueryDef {
        let params = query
            .params()
            .map(|params| self.lower_params(&params, "query"))
            .unwrap_or_default();
        let return_type = query
            .return_type()
            .and_then(|return_type| self.lower_query_return(&return_type));
        self.check_member_attrs(query.syntax(), MemberKind::Query);
        let param_types = self.param_expr_types(query.params().as_ref());
        // A query always has a `result` in an `ensure`; a return shape outside
        // the subset carries its own unsupported reason.
        let result_type = Some(match query.return_type() {
            Some(declared) => self.result_expr_type(&declared),
            None => ExprType::Unsupported("an absent return type".to_string()),
        });
        let contracts = self.lower_contracts(query.syntax(), name, true, &param_types, result_type);
        // The RPC bounds (ridl §9, ADR-0015 decisions 2–4), exactly as on a
        // command; a query's response bound covers the reply.
        let timing = self.resolve_member_timing(
            query.timing(),
            member_name_range(query.name(), query.syntax()),
            timing::InteractionKind::Query,
        );
        v2::QueryDef {
            params,
            return_type,
            contracts,
            timing,
            family: v2::Family::Dispatch as i32,
        }
    }

    /// The four return shapes (ridl §7): named type, named-field tuple, and
    /// stream lower as `ReturnType.value`; the inline fallible `T | E`
    /// lowers as `ReturnType.fallible`. An empty tuple is RIDL-105 and
    /// lowers nothing — a query returning `()` has no representable return.
    /// A bare return or a fallible arm that names a primitive keyword instead
    /// of a `type_ref` (ridl Appendix C) draws FORM-102 and lowers the
    /// written keyword in its place (a named value for a bare return, the
    /// arm's string in a `T | E`), with no resolved symbol.
    fn lower_query_return(&mut self, return_type: &ast::ReturnType) -> Option<v2::ReturnType> {
        let kind = if let Some(tuple) = return_type.tuple_type() {
            if tuple.fields().next().is_none() {
                self.error(
                    DiagCode::RIDL_105,
                    return_type.syntax().text_range(),
                    "query returning `()` — a query must return a value; use `command`".to_string(),
                );
                return None;
            }
            let lowered = self.lower_field_type(&ast::FieldType::Tuple(tuple), false);
            v2::return_type::Kind::Value(lowered.ty)
        } else if let Some(stream) = return_type.stream_type() {
            v2::return_type::Kind::Value(self.lower_stream(&stream))
        } else if let Some(fallible) = return_type.fallible_type() {
            // gf §6.1: the left arm is a non-error success type; the right arm
            // is exactly one error type. An error-typed left arm is the
            // arm-order mistake — the dominant diagnostic, so the right arm is
            // not separately reported; otherwise a non-error right arm draws
            // the "not an error type" message. Both are RIDL-303 (a fallible
            // return with no success path). The arms lower canonically either
            // way (honest lowering); the transport identity is derived, never
            // stored (ADR-0008 decision 4).
            let ok_path = fallible.ok();
            let err_path = fallible.err();
            let arm_message = |keyword: &str| {
                format!(
                    "`{keyword}` is a primitive, and each arm of an inline `T | E` is a \
                     named type — declare a `type` for it (ridl §10.1)"
                )
            };
            let (ok, ok_symbol) = match &ok_path {
                Some(path) => self.resolve_return_type_ref(path, arm_message),
                None => (String::new(), None),
            };
            let (err, err_symbol) = match &err_path {
                Some(path) => self.resolve_return_type_ref(path, arm_message),
                None => (String::new(), None),
            };
            if let (Some(path), Some(symbol)) = (&ok_path, &ok_symbol)
                && symbol.is_error
            {
                self.error(
                    DiagCode::RIDL_303,
                    path.syntax().text_range(),
                    format!(
                        "success arm `{}` is an error type — write `T | E` with the error arm second",
                        symbol.name
                    ),
                );
            } else if let (Some(path), Some(symbol)) = (&err_path, &err_symbol)
                && !symbol.is_error
            {
                self.error(
                    DiagCode::RIDL_303,
                    path.syntax().text_range(),
                    format!(
                        "`{}` is not an error type — compose failure kinds into an error union first",
                        symbol.name
                    ),
                );
            }
            v2::return_type::Kind::Fallible(v2::FallibleType { ok, err })
        } else {
            let path = return_type.type_ref()?;
            // RIDL-303: a bare error type in return position has no success
            // path (ridl §10.1) — a bare error `enum`/`struct`/`union` or a
            // named `error union` alike. A named *result* union is not an
            // error type (it is `is_result`), so it lowers here legally; its
            // canonical-form lint (RIDL-308) is task 19, not an error.
            let (named, symbol) = self.resolve_return_type_ref(&path, |keyword| {
                format!(
                    "`{keyword}` is a primitive, and a query return is a named type, a \
                     named-field tuple, an inline `T | E` or a stream — declare a `type` for \
                     it (ridl §7.1)"
                )
            });
            if let Some(symbol) = &symbol
                && symbol.is_error
            {
                self.error(
                    DiagCode::RIDL_303,
                    path.syntax().text_range(),
                    format!(
                        "query returns a bare error type `{}` — a query with no success path is not a query",
                        symbol.name
                    ),
                );
            }
            v2::return_type::Kind::Value(v2::FieldType {
                optional: false,
                kind: Some(v2::field_type::Kind::Named(named)),
            })
        };
        Some(v2::ReturnType { kind: Some(kind) })
    }

    /// Resolves a type reference to its canonical IR string: `pkg.Name` for
    /// a cross-package reference, the bare name for a same-package one, and
    /// the written text when unresolved (already reported; honest lowering).
    fn lower_type_ref(&mut self, path: &ast::PathType) -> String {
        match self.resolve_type_path(path) {
            PathTarget::Symbol(symbol) => self.canonical_ref(&symbol),
            PathTarget::Unresolved(written) => written,
        }
    }

    /// Resolves a fallible-return arm or a parameter type to its canonical IR
    /// string plus the resolved symbol — the symbol carries the `is_error`
    /// flag the arm rules (RIDL-303) and the parameter rule (RIDL-304) read.
    /// An unresolved reference carries its written text (already reported).
    fn resolve_arm(&mut self, path: &ast::PathType) -> (String, Option<Symbol>) {
        match self.resolve_type_path(path) {
            PathTarget::Symbol(symbol) => (self.canonical_ref(&symbol), Some(symbol)),
            PathTarget::Unresolved(written) => (written, None),
        }
    }

    /// Resolves a query-return `type_ref` (a bare return or one arm of an
    /// inline `T | E`), reporting FORM-102 when the path is a primitive
    /// keyword rather than a `type_ref` (ridl Appendix C: `return_type` and
    /// `fallible_type` both admit only `type_ref`). A primitive keyword lowers
    /// as its own text with no resolved symbol (honest lowering), so it never
    /// draws RIDL-303 as well. `message` builds the FORM-102 text from the
    /// keyword found.
    fn resolve_return_type_ref(
        &mut self,
        path: &ast::PathType,
        message: impl FnOnce(&str) -> String,
    ) -> (String, Option<Symbol>) {
        match primitive_path_keyword(path) {
            Some(keyword) => {
                self.error(
                    DiagCode::FORM_102,
                    path.syntax().text_range(),
                    message(&keyword),
                );
                (keyword, None)
            }
            None => self.resolve_arm(path),
        }
    }

    /// Whether `symbol` names a typl **result union** — a non-error union with
    /// exactly one error arm and one success arm (typl §10.2). Recomputed from
    /// the union's arms here because the `is_result` flag lives only in the
    /// lowered IR; each arm resolves in the union's own defining package
    /// (mirrors [`Checker::lower_union`]). An unresolved or primitive arm makes
    /// the union not a clean result union.
    pub(crate) fn union_is_result(&self, symbol: &Symbol) -> bool {
        if symbol.kind != SymbolKind::Union {
            return false;
        }
        let Some(Definition::Union(decl)) = self.find_definition(symbol) else {
            return false;
        };
        if decl.is_error() {
            return false;
        }
        let Some(package) = self.package_handle(&symbol.package) else {
            return false;
        };
        let resolution = resolve_package(self.db, self.ws, package, self.std);
        let mut error_arms = 0usize;
        let mut success_arms = 0usize;
        for child in decl.syntax().children() {
            let Some(arm) = ast::UnionArm::cast(child) else {
                continue;
            };
            let Some(path) = arm.type_ref() else {
                return false;
            };
            if primitive_path_keyword(&path).is_some() {
                return false;
            }
            match self.lookup_path_in(&resolution, &path) {
                Some(arm_symbol) if arm_symbol.is_error => error_arms += 1,
                Some(_) => success_arms += 1,
                None => return false,
            }
        }
        error_arms == 1 && success_arms == 1
    }

    /// RIDL-106: a timing annotation on `fixed`, the one kind that carries
    /// none.
    ///
    /// The grammar accepts `@` on all five kinds so that the narrowing is a
    /// semantic rule with a semantic message. `command` and `query` were in
    /// this rule until ADR-0015 decision 2 admitted the range form on both;
    /// their timing now resolves in the timing pass, and `fixed`
    /// remains the only kind whose annotation is rejected here.
    fn reject_timing(&mut self, timing: &ast::Timing) {
        self.error(
            DiagCode::RIDL_106,
            timing.syntax().text_range(),
            "a timing annotation is not valid on `fixed` — a `fixed` is provisioned externally \
             and never republished, so it has no rate floor and no staleness bound. Timing \
             belongs to `signal`, `event`, and (as a range) `command` and `query` (ridl §9)"
                .to_string(),
        );
    }

    /// `fixed Name : (type_ref | array_type)` (ridl §8, Appendix C) — no
    /// init, no timing, no attribute block (RIDL-106).
    fn lower_fixed(&mut self, fin: &ast::FixedDef) -> v2::FixedDef {
        let payload = match fin.payload() {
            Some(ast::FieldType::Path(path)) => Some(v2::FieldType {
                optional: false,
                kind: Some(v2::field_type::Kind::Named(self.lower_type_ref(&path))),
            }),
            // An array payload lowers through the typl field-type path, which
            // resolves the element and validates the bounds (typl §12.1).
            Some(array @ ast::FieldType::Array(_)) => Some(self.lower_field_type(&array, false).ty),
            Some(other) => {
                self.error(
                    DiagCode::FORM_102,
                    other.syntax().text_range(),
                    "fixed payload must be a named type or an array".to_string(),
                );
                None
            }
            // A stream payload (FORM-102, `check_stream_positions`) or a
            // parse error already reported.
            None => None,
        };
        if let Some(init) = init_value_child(fin.syntax()) {
            self.error(
                DiagCode::FORM_102,
                init.syntax().text_range(),
                "init value not valid on fixed".to_string(),
            );
        }
        if let Some(timing) = fin.timing() {
            self.reject_timing(&timing);
        }
        if let Some(block) = fin.attr_block() {
            self.error(
                DiagCode::RIDL_106,
                block.syntax().text_range(),
                "an attribute block is not valid on `fixed` — a `fixed` has no timing to \
                 override and no contract to state, because it is provisioned externally and \
                 never changes while the software runs (ridl §8)"
                    .to_string(),
            );
        }
        self.check_member_attrs(fin.syntax(), MemberKind::Fixed);
        v2::FixedDef { payload }
    }

    /// `param_type = type_ref | stream_type` (ridl Appendix C) — `noun`
    /// names the callable kind in the FORM-102 message. A parameter whose
    /// shape is rejected lowers with no type (already reported).
    fn lower_params(&mut self, params: &ast::ParamList, noun: &str) -> Vec<v2::Param> {
        // RIDL-149 over one parameter list (ADR-0016 decisions 3 and 4). Two
        // parameter names that collide after the transform become one binding
        // in a target whose namespace is snake_case — in Rust, one function
        // with two identically named arguments, which does not compile. A
        // pre-pass rather than a check inside the map, because the map's
        // closure returns the lowered `Param` and threading the seen-set
        // through it would not read any clearer.
        //
        // RIDL-413 (issue #244) runs first, keyed on the raw source name: an
        // exact duplicate collides trivially under any name transform, and
        // RIDL-149's message describes a transform that did nothing, so an
        // exact duplicate must never reach the projection map below.
        let mut declared: HashMap<String, TextRange> = HashMap::new();
        let mut projected: HashMap<String, (String, TextRange)> = HashMap::new();
        for param in params.params() {
            let Some(name) = member_name(param.name()) else {
                continue;
            };
            let range = member_name_range(param.name(), param.syntax());
            if let Some(first) = declared.get(&name).copied() {
                self.duplicate_param(&name, range, first);
            } else {
                declared.insert(name.clone(), range);
                let projection = snake_case(&name);
                if let Some((first_name, first)) = projected.get(&projection).cloned() {
                    self.colliding_projected_name(
                        &name,
                        &first_name,
                        &Collision::Snake(projection),
                        range,
                        first,
                    );
                } else {
                    projected.insert(projection, (name, range));
                }
            }
        }
        params
            .params()
            .map(|param| {
                let name = member_name(param.name()).unwrap_or_default();
                let r#type = match param.param_type() {
                    Some(ast::ParamType::Field(ast::FieldType::Path(path))) => {
                        let (canonical, symbol) = self.resolve_arm(&path);
                        // RIDL-304 (warning): an error-typed or result-union
                        // parameter sends failure toward a provider — the
                        // wrong direction for the failure channel (ridl §10.1,
                        // §16.3).
                        if let Some(symbol) = &symbol {
                            if symbol.is_error {
                                self.warning(
                                    DiagCode::RIDL_304,
                                    path.syntax().text_range(),
                                    format!(
                                        "{noun} parameter `{name}` has error type `{}` — failure flowing toward a provider",
                                        symbol.name
                                    ),
                                );
                            } else if self.union_is_result(symbol) {
                                self.warning(
                                    DiagCode::RIDL_304,
                                    path.syntax().text_range(),
                                    format!(
                                        "{noun} parameter `{name}` has result-union type `{}` — failure flowing toward a provider",
                                        symbol.name
                                    ),
                                );
                            }
                        }
                        Some(v2::FieldType {
                            optional: false,
                            kind: Some(v2::field_type::Kind::Named(canonical)),
                        })
                    }
                    Some(ast::ParamType::Field(other)) => {
                        self.error(
                            DiagCode::FORM_102,
                            other.syntax().text_range(),
                            format!("{noun} parameter must be a named type or a stream"),
                        );
                        None
                    }
                    Some(ast::ParamType::Stream(stream)) => Some(self.lower_stream(&stream)),
                    None => None,
                };
                let doc_info = docs::scan(&param.doc_comments());
                let (links, see) = self.doc_links(&doc_info);
                v2::Param {
                    name,
                    r#type,
                    doc: doc_info.doc,
                    links,
                    see,
                    since: doc_info.since,
                }
            })
            .collect()
    }

    /// Lowers a stream `<T>` to `FieldType.stream` (ridl §12). RIDL-202: the
    /// element is a named type or raw `string`/`bytes` (§12.2); a primitive
    /// keyword element parses as a path, is reported, and lowers its written
    /// text (honest lowering).
    fn lower_stream(&mut self, stream: &ast::StreamType) -> v2::FieldType {
        let element = if let Some(path) = stream.element_type() {
            if primitive_path_keyword(&path).is_some() {
                self.error(
                    DiagCode::RIDL_202,
                    path.syntax().text_range(),
                    format!(
                        "`{}` is a primitive, and a stream element is a named type or the raw \
                         `string`/`bytes` spelling — declare a `type` for it, so the element \
                         carries the range, unit and bounds one element promises (ridl §12.2)",
                        significant_text(path.syntax()),
                    ),
                );
                Some(v2::stream_type::Element::Named(significant_text(
                    path.syntax(),
                )))
            } else {
                Some(v2::stream_type::Element::Named(self.lower_type_ref(&path)))
            }
        } else if stream.string_token().is_some() {
            Some(v2::stream_type::Element::Primitive(
                v2::PrimitiveType::String as i32,
            ))
        } else if stream.bytes_token().is_some() {
            Some(v2::stream_type::Element::Primitive(
                v2::PrimitiveType::Bytes as i32,
            ))
        } else {
            // A missing element was a parse error.
            None
        };
        v2::FieldType {
            optional: false,
            kind: Some(v2::field_type::Kind::Stream(v2::StreamType { element })),
        }
    }

    /// The attribute registry (`ridl_core::attributes`) over the member's attr
    /// block (if any): a `require`/`ensure` predicate on a site its row does
    /// not name draws RIDL-301 or RIDL-302; a plain key with a row draws
    /// FORM-107, because no row names a member site; a key with no row draws
    /// FORM-106; a repeated key draws FORM-108.
    ///
    /// Recorded deferral (gf §4.5): attribute keys are doctrine-bound to
    /// become contextual (recognised only inside `[ ]`, not registry words).
    /// That downgrade is not implemented: `init` stays family-reserved —
    /// `[ init = X ]` already draws FORM-105 at parse, and signal init is the
    /// bare `= value` form (ADR-0008 decision 2) — so no key is special-cased
    /// here.
    fn check_member_attrs(&mut self, member: &ridl_syntax::SyntaxNode, kind: MemberKind) {
        let Some(block) = member.children().find_map(ast::AttrBlock::cast) else {
            return;
        };
        let noun = kind.noun();
        let mut seen: HashSet<String> = HashSet::new();
        for attribute in block.attributes() {
            match attribute.predicate_kind() {
                Some(ast::PredicateKind::Require) => {
                    if !kind.registry_allows("require") {
                        self.error(
                            DiagCode::RIDL_301,
                            attribute.syntax().text_range(),
                            format!(
                                "`require` not valid on {noun} — contracts belong to `command` and `query`"
                            ),
                        );
                    }
                }
                Some(ast::PredicateKind::Ensure) => {
                    if !kind.registry_allows("ensure") {
                        if matches!(kind, MemberKind::Command) {
                            self.error(
                                DiagCode::RIDL_302,
                                attribute.syntax().text_range(),
                                "`ensure` not valid on command — a command has no result to observe"
                                    .to_string(),
                            );
                        } else {
                            self.error(
                                DiagCode::RIDL_301,
                                attribute.syntax().text_range(),
                                format!(
                                    "`ensure` not valid on {noun} — contracts belong to `query`"
                                ),
                            );
                        }
                    }
                }
                None => {
                    // A reserved-word key already drew FORM-105 at parse and
                    // carries no name node.
                    let Some(key) = member_name(attribute.key()) else {
                        continue;
                    };
                    let range = attribute.syntax().text_range();
                    match ridl_core::attributes::lookup(&key) {
                        Some(_) => self.error(
                            DiagCode::FORM_107,
                            range,
                            format!("attribute `{key}` not valid on {noun}"),
                        ),
                        None => self.error(
                            DiagCode::FORM_106,
                            range,
                            format!("unknown attribute key `{key}`"),
                        ),
                    }
                    if !seen.insert(key.clone()) {
                        self.error(
                            DiagCode::FORM_108,
                            range,
                            format!("duplicate attribute key `{key}`"),
                        );
                    }
                }
            }
        }
    }

    /// Classifies every stream `<T>` in a ridl-profile file by position
    /// (ridl §12.3): legal in interaction position (params and returns —
    /// a command return is already RIDL-104 wholesale), RIDL-201 on
    /// signal/event payloads, FORM-102 on `fixed`, TYPL-301 anywhere else
    /// (struct fields and collections — the task 3 parser hand-off).
    fn check_stream_positions(&mut self, source: &ast::SourceFile) {
        for node in source.syntax().descendants() {
            if node.kind() != SyntaxKind::StreamType {
                continue;
            }
            let range = node.text_range();
            match node.parent().map(|parent| parent.kind()) {
                Some(SyntaxKind::Param | SyntaxKind::ReturnType) => {}
                Some(SyntaxKind::SignalDef) => self.error(
                    DiagCode::RIDL_201,
                    range,
                    "a stream `<T>` is not valid on a signal payload — a signal already is the \
                     stream for state, publishing its current value on the bounds it declares. \
                     A stream is for an RPC-scoped transfer with a beginning and an end, so it \
                     belongs on a `command` parameter or a `query` return (ridl §12.3)"
                        .to_string(),
                ),
                Some(SyntaxKind::EventDef) => self.error(
                    DiagCode::RIDL_201,
                    range,
                    "a stream `<T>` is not valid on an event payload — an unbounded push of \
                     occurrences is what the event itself is. A stream is for an RPC-scoped \
                     transfer with a beginning and an end, so it belongs on a `command` \
                     parameter or a `query` return (ridl §12.3)"
                        .to_string(),
                ),
                Some(SyntaxKind::FixedDef) => self.error(
                    DiagCode::FORM_102,
                    range,
                    "stream `<T>` not valid on fixed".to_string(),
                ),
                _ => self.error(
                    DiagCode::TYPL_301,
                    range,
                    "stream type `<T>` not valid on a struct field or collection — interaction parameters and query returns only"
                        .to_string(),
                ),
            }
        }
    }

    /// The value domain of a resolved named type.
    fn symbol_init_target(&self, symbol: &Symbol) -> InitTarget {
        match self.find_definition(symbol) {
            Some(Definition::Type(decl)) => InitTarget::Scalar(backing_class(decl.backing())),
            Some(Definition::Enum(decl)) => InitTarget::Enum(
                decl.values()
                    .filter_map(
                        |member| match member.value().map(|value| literal_kind(&value)) {
                            Some(LitKind::Number { value }) => Some(value),
                            _ => None,
                        },
                    )
                    .collect(),
            ),
            Some(Definition::Struct(_) | Definition::Union(_) | Definition::EnumSet(_)) => {
                InitTarget::Composite
            }
            _ => InitTarget::Unknown,
        }
    }

    fn field_init_target(&self, ty: &v2::FieldType) -> InitTarget {
        match ty.kind.as_ref() {
            Some(v2::field_type::Kind::Named(name)) => self
                .resolve_canonical(name)
                .map(|symbol| self.symbol_init_target(&symbol))
                .unwrap_or(InitTarget::Unknown),
            Some(v2::field_type::Kind::Primitive(primitive)) => {
                InitTarget::Scalar(init_primitive_class(*primitive))
            }
            Some(v2::field_type::Kind::InlineScalar(scalar)) => InitTarget::Scalar(
                match scalar
                    .backing
                    .as_ref()
                    .and_then(|backing| backing.kind.as_ref())
                {
                    Some(v2::backing::Kind::Primitive(primitive)) => {
                        init_primitive_class(*primitive)
                    }
                    Some(v2::backing::Kind::Unit(_)) => BackingClass::Float,
                    None => BackingClass::Unknown,
                },
            ),
            Some(_) => InitTarget::Composite,
            None => InitTarget::Unknown,
        }
    }

    /// The full scalar constraint used by a field or signal init, retaining
    /// a numeric step even when the type is referenced from another package.
    fn named_init_constraint(&self, symbol: &Symbol) -> Option<v2::Constraint> {
        if let Some(constraint) = self.named_string_constraint(symbol) {
            return Some(constraint);
        }
        let Definition::Type(decl) = self.find_definition(symbol)? else {
            return None;
        };
        let package = self.package_handle(&symbol.package)?;
        let step = decl
            .constraint()?
            .step()
            .and_then(|literal| self.numeric_literal_in(package, &literal));
        Some(v2::Constraint {
            step: step.map(|value| value.to_decimal_string()),
            ..Default::default()
        })
    }

    /// Scalar constraints used by a signal override, matching struct fields.
    fn payload_scalar_parts(&self, symbol: &Symbol) -> ScalarParts {
        if symbol.kind != SymbolKind::Type {
            return ScalarParts::empty();
        }
        let (min, max) = self.named_scalar_bounds(symbol).unwrap_or((None, None));
        ScalarParts {
            constraint: self.named_init_constraint(symbol),
            width: None,
            min,
            max,
        }
    }

    // --- fixed-width analysis ---------------------------------------------

    /// Whether a field type is fixed-width in the given package view.
    /// `visiting` breaks reference cycles (a recursive shape is TYPL-206
    /// elsewhere; here it is simply not fixed).
    ///
    /// A string- or bytes-backed field is never fixed, even with a fixed length
    /// bound: the Rust backend realizes those backings as `String` and
    /// `Vec<u8>` (not `[u8; N]`), which carry no `#[repr(C)]` ABI, and the C
    /// header has no fixed C type for them. Excluding them keeps `fixed_layout`
    /// an honest promise — a fixed-layout struct really is a clean C ABI (C2).
    fn field_type_is_fixed(
        &self,
        resolution: &Resolution,
        field_type: &ast::FieldType,
        visiting: &mut HashSet<(String, String)>,
    ) -> bool {
        match field_type {
            ast::FieldType::Optional(_) | ast::FieldType::Map(_) => false,
            ast::FieldType::Primitive(node) => {
                let (_, class) = primitive_of(node);
                match class {
                    BackingClass::Boolean | BackingClass::Integer | BackingClass::Float => true,
                    BackingClass::Str | BackingClass::Bytes | BackingClass::Unknown => false,
                }
            }
            ast::FieldType::Path(path) => match self.lookup_path_in(resolution, path) {
                Some(symbol) => self.symbol_is_fixed(&symbol, visiting),
                None => false,
            },
            ast::FieldType::Tuple(tuple) => tuple.fields().all(|field| {
                field
                    .field_type()
                    .is_some_and(|inner| self.field_type_is_fixed(resolution, &inner, visiting))
            }),
            ast::FieldType::Array(array) => {
                array
                    .bound()
                    .is_some_and(|bound| self.bound_is_fixed(&bound))
                    && array.element().is_some_and(|element| {
                        self.field_type_is_fixed(resolution, &element, visiting)
                    })
            }
        }
    }

    fn bound_is_fixed(&self, bound: &ast::Bound) -> bool {
        if bound.dotdot_token().is_none() {
            return bound.min().is_some();
        }
        let min = bound
            .min()
            .and_then(|literal| self.numeric_literal(&literal));
        let max = bound
            .max()
            .and_then(|literal| self.numeric_literal(&literal));
        matches!((min, max), (Some(min), Some(max)) if min == max)
    }

    fn symbol_is_fixed(&self, symbol: &Symbol, visiting: &mut HashSet<(String, String)>) -> bool {
        let key = (symbol.package.clone(), symbol.name.clone());
        if !visiting.insert(key.clone()) {
            return false;
        }
        let result = match symbol.kind {
            SymbolKind::Enum | SymbolKind::EnumSet => true,
            SymbolKind::Union | SymbolKind::Const | SymbolKind::Interface | SymbolKind::Service => {
                false
            }
            SymbolKind::Type => match self.find_definition(symbol) {
                Some(Definition::Type(decl)) => match decl.backing() {
                    Some(ast::Backing::Unit(_)) => true,
                    Some(ast::Backing::Primitive(node)) => {
                        let (_, class) = primitive_of(&node);
                        match class {
                            BackingClass::Boolean | BackingClass::Integer | BackingClass::Float => {
                                true
                            }
                            // A string/bytes-backed named type is never fixed,
                            // even with a fixed length bound — see
                            // `field_type_is_fixed` (C2).
                            BackingClass::Str | BackingClass::Bytes | BackingClass::Unknown => {
                                false
                            }
                        }
                    }
                    None => false,
                },
                _ => false,
            },
            SymbolKind::Struct => match (
                self.find_definition(symbol),
                self.package_handle(&symbol.package),
            ) {
                (Some(Definition::Struct(decl)), Some(package)) => {
                    let resolution = resolve_package(self.db, self.ws, package, self.std);
                    decl.members().all(|member| match member {
                        ast::StructMember::Reserved(_) => false,
                        ast::StructMember::Field(field) => match field.field_type() {
                            Some(ast::FieldType::Optional(_)) | None => false,
                            Some(inner) => self.field_type_is_fixed(&resolution, &inner, visiting),
                        },
                    })
                }
                _ => false,
            },
        };
        visiting.remove(&key);
        result
    }

    // --- recursion (TYPL-206) ---------------------------------------------

    /// DFS over the composite reference graph: every struct/union of the
    /// checked package that can reach itself — directly or through any chain
    /// of composite references, across packages — is TYPL-206 (§7.3).
    ///
    /// Cross-package scope, on record: the resolver's TYPL-004 walks import
    /// edges only, so a qualified-ref-only cycle (`a` holds
    /// `struct S { x: b.T }`, `b` holds `struct T { y: a.S }`, no imports)
    /// escapes it — this DFS follows qualified references and closes exactly
    /// that case. A qualified-ref-only mutual reference between packages
    /// through *non-composite* declarations (a const in `a` typed by a type
    /// of `b` and the reverse) stays permitted, as accepted: range bounds
    /// cannot take qualified references (a bound literal is a single
    /// identifier), so such a shape carries no unbounded wire size and no
    /// resolution ambiguity, and no diagnostic covers it.
    fn check_recursion(&mut self, starts: &[(String, usize, TextRange)]) {
        for (name, file_index, range) in starts {
            let start = (self.package_name.clone(), name.clone());
            let mut path = vec![start.clone()];
            let mut visited = HashSet::new();
            if self.reaches_start(&start, &start, &mut visited, &mut path) {
                let chain = path
                    .iter()
                    .skip(1)
                    .map(|(package, name)| {
                        if *package == self.package_name {
                            name.clone()
                        } else {
                            format!("{package}.{name}")
                        }
                    })
                    .collect::<Vec<_>>()
                    .join("` -> `");
                self.current_file = *file_index;
                self.error(
                    DiagCode::TYPL_206,
                    *range,
                    format!("recursive composite reference: `{name}` -> `{chain}`"),
                );
            }
        }
    }

    /// Whether any composite edge from `node` leads back to `start`. `path`
    /// carries the cycle for the diagnostic.
    fn reaches_start(
        &self,
        node: &(String, String),
        start: &(String, String),
        visited: &mut HashSet<(String, String)>,
        path: &mut Vec<(String, String)>,
    ) -> bool {
        for edge in self.composite_edges(node) {
            path.push(edge.clone());
            if edge == *start {
                return true;
            }
            if visited.insert(edge.clone()) && self.reaches_start(&edge, start, visited, path) {
                return true;
            }
            path.pop();
        }
        false
    }

    /// The composite-typed references in the body of `(package, name)`,
    /// resolved in that package's own view.
    fn composite_edges(&self, node: &(String, String)) -> Vec<(String, String)> {
        let (package_name, decl_name) = node;
        let Some(package) = self.package_handle(package_name) else {
            return Vec::new();
        };
        let resolution = resolve_package(self.db, self.ws, package, self.std);
        let Some(symbol) = resolution.symbols.get(decl_name) else {
            return Vec::new();
        };
        let definition = match self.find_definition(symbol) {
            Some(definition @ (Definition::Struct(_) | Definition::Union(_))) => definition,
            _ => return Vec::new(),
        };
        let mut edges = Vec::new();
        for descendant in definition.syntax().descendants() {
            let Some(path) = ast::PathType::cast(descendant) else {
                continue;
            };
            let Some(target) = self.lookup_path_in(&resolution, &path) else {
                continue;
            };
            if matches!(target.kind, SymbolKind::Struct | SymbolKind::Union) {
                edges.push((target.package, target.name));
            }
        }
        edges
    }
}

// --- free helpers ---------------------------------------------------------

/// The `regex` crate's verdict on every pattern body compiled so far, keyed
/// on the pattern text: `None` when the crate compiles the pattern, the
/// [`regex_crate_refusal`] reason when it does not (TYPL-220). A full
/// `regex::Regex::new` compile of a pattern with a Unicode class under a
/// counted repetition costs tens of milliseconds, and the language server
/// runs [`check_package`] again on each edit, so the verdict is kept across
/// checks, process-wide, rather than in the [`Checker`] that one check builds
/// (issue #603). The verdict is a function of the pattern text and the
/// `regex` version this binary links, and of nothing else, so a recorded
/// verdict is the one the crate would give again. The record keeps the
/// verdict and not the compiled regex, and it is emptied when it reaches
/// [`REGEX_CRATE_VERDICTS_BOUND`] entries, so a long-running process cannot
/// grow its entry count without limit.
static REGEX_CRATE_VERDICTS: LazyLock<Mutex<HashMap<String, Option<String>>>> =
    LazyLock::new(Mutex::default);

/// The number of verdicts [`REGEX_CRATE_VERDICTS`] holds before it is
/// emptied: more patterns than a workspace declares. It caps the number of
/// entries and not their size: the pattern text of an entry has no length
/// limit here, so the record has no fixed byte bound.
const REGEX_CRATE_VERDICTS_BOUND: usize = 1024;

/// The reason the `regex` crate refuses `body`, or `None` when the crate
/// compiles it, kept in [`REGEX_CRATE_VERDICTS`] ([`recorded_verdict`]).
fn regex_crate_verdict(body: &str) -> Option<String> {
    recorded_verdict(&REGEX_CRATE_VERDICTS, body, |body| {
        regex::Regex::new(body)
            .err()
            .map(|error| regex_crate_refusal(&error))
    })
}

/// The verdict `compile` gives for `body`, read from `verdicts` when it was
/// recorded before, and computed and recorded there otherwise. `compile`
/// runs outside the lock, so a slow pattern on one thread does not hold up a
/// lookup on another. Two threads that compile the same pattern at once both
/// return the recorded verdict: the first records the verdict it computed,
/// and the second finds the entry already present, changes nothing and
/// returns that entry, so every caller gets one verdict for one pattern
/// (issue #648). Recording a new pattern empties `verdicts` first when it
/// holds [`REGEX_CRATE_VERDICTS_BOUND`] entries.
fn recorded_verdict(
    verdicts: &Mutex<HashMap<String, Option<String>>>,
    body: &str,
    compile: impl FnOnce(&str) -> Option<String>,
) -> Option<String> {
    let recorded = verdicts
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
        .get(body)
        .cloned();
    if let Some(verdict) = recorded {
        return verdict;
    }
    let verdict = compile(body);
    let mut verdicts = verdicts.lock().unwrap_or_else(PoisonError::into_inner);
    if verdicts.len() >= REGEX_CRATE_VERDICTS_BOUND && !verdicts.contains_key(body) {
        verdicts.clear();
    }
    verdicts.entry(body.to_string()).or_insert(verdict).clone()
}

/// The reason the `regex` crate gives for refusing a pattern, on one line
/// (TYPL-220). A syntax error renders as several lines — the pattern, a caret
/// line, and an `error: ` line — and only the last is the reason.
fn regex_crate_refusal(error: &regex::Error) -> String {
    match error {
        regex::Error::CompiledTooBig(limit) => format!(
            "the compiled pattern exceeds the crate's size limit of {limit} bytes; a counted \
             repetition inside another counted repetition is the usual cause"
        ),
        other => {
            let rendered = other.to_string();
            rendered
                .lines()
                .rev()
                .find_map(|line| line.strip_prefix("error: "))
                .map_or_else(|| rendered.clone(), str::to_string)
        }
    }
}

/// The name RIDL-142 suggests for a service written as `written` in `package`
/// (ADR-0034 decision 5): the written segments without the leading run they
/// share with the package name (the last segment when nothing is left), each
/// split at `_`, written with an upper-case first letter and joined. When
/// `taken` holds the result, the first of the result followed by `Service`,
/// `Service2`, `Service3`, … that it does not hold. A name that would not
/// start with an upper-case letter is prefixed with `Service`, so the rule is total.
pub(crate) fn suggested_service_name(
    package: &str,
    written: &str,
    taken: &dyn Fn(&str) -> bool,
) -> String {
    let segments: Vec<&str> = written
        .split('.')
        .filter(|segment| !segment.is_empty())
        .collect();
    let shared = segments
        .iter()
        .zip(package.split('.'))
        .take_while(|(segment, package_segment)| *segment == package_segment)
        .count();
    let kept = if shared < segments.len() {
        &segments[shared..]
    } else {
        &segments[segments.len().saturating_sub(1)..]
    };
    let mut base = String::new();
    for part in kept.iter().flat_map(|segment| segment.split('_')) {
        let mut chars = part.chars().filter(char::is_ascii_alphanumeric);
        if let Some(first) = chars.next() {
            base.push(first.to_ascii_uppercase());
            base.extend(chars);
        }
    }
    if !base.starts_with(|c: char| c.is_ascii_uppercase()) {
        base.insert_str(0, "Service");
    }
    if !taken(&base) {
        return base;
    }
    let mut suffix = 1;
    loop {
        let candidate = if suffix == 1 {
            format!("{base}Service")
        } else {
            format!("{base}Service{suffix}")
        };
        if !taken(&candidate) {
            return candidate;
        }
        suffix += 1;
    }
}

/// The declared name of a body member (field, arm, enum value, bit,
/// tombstone) — these nodes carry a `name()` accessor but not the `HasName`
/// trait.
fn member_name(name: Option<ast::Name>) -> Option<String> {
    Some(name?.ident_token()?.text().to_string())
}

/// The declared name of a top-level item as written, read off the tree rather
/// than off a typed node so that [`Checker::check_exposure`] stays independent
/// of the declaration kinds: a typl definition and an `interface` carry a
/// `Name`, a `service` carries its `DottedName`, one segment when declared
/// correctly (ridl §14.5). `None` for
/// an item that declares no name of its own — a `package` header, a bare
/// `import`, or a declaration the parser recovered without one.
fn item_declared_name(item: &ridl_syntax::SyntaxNode) -> Option<String> {
    item.children()
        .find(|child| matches!(child.kind(), SyntaxKind::Name | SyntaxKind::DottedName))
        .map(|child| significant_text(&child))
}

/// The source range of the first `PathExpr` in `clause` spelled `name`.
///
/// Presentation only: which names a clause binds to the package vocabulary is
/// decided by [`expr::collect_refs`] against the clause's own scope, and a
/// given name resolves the same way everywhere inside one clause, so the first
/// occurrence is the right place to point at.
fn clause_ref_range(clause: &ast::Expr, name: &str) -> Option<TextRange> {
    clause
        .syntax()
        .descendants()
        .filter_map(ast::PathExpr::cast)
        .find_map(|path| {
            let token = path.name_token()?;
            (token.text() == name).then(|| token.text_range())
        })
}

/// The source range of a member's name, or the whole node on a malformed
/// tree.
fn member_name_range(name: Option<ast::Name>, node: &ridl_syntax::SyntaxNode) -> TextRange {
    match name {
        Some(name) => name.syntax().text_range(),
        None => node.text_range(),
    }
}

/// The declaration whose field names TYPL-215 keeps unique: a struct
/// (typl §7) or a tuple (typl §11).
#[derive(Clone, Copy)]
enum FieldContainer {
    Struct,
    Tuple,
}

/// The interaction kind an attribute block sits on, for the ridl §13
/// predicate table and the gf §4.3 allow-list messages.
#[derive(Clone, Copy, PartialEq, Eq)]
enum MemberKind {
    Signal,
    Event,
    Command,
    Query,
    Fixed,
}

impl MemberKind {
    fn noun(self) -> &'static str {
        match self {
            Self::Signal => "signal",
            Self::Event => "event",
            Self::Command => "command",
            Self::Query => "query",
            Self::Fixed => "fixed",
        }
    }

    /// The registry site of the member, or `None` for a kind no row names: a
    /// key on a signal, an event or a fixed is then FORM-107 when it has a
    /// row and FORM-106 when it has none.
    fn registry_site(self) -> Option<ridl_core::attributes::Site> {
        use ridl_core::attributes::Site;
        match self {
            Self::Command => Some(Site::Command),
            Self::Query => Some(Site::Query),
            Self::Signal | Self::Event | Self::Fixed => None,
        }
    }

    /// Whether the registry row of `key` names this member's site.
    fn registry_allows(self, key: &str) -> bool {
        self.registry_site().is_some_and(|site| {
            ridl_core::attributes::lookup(key).is_some_and(|row| row.allows(site))
        })
    }
}

/// The Stratum-2 contract-error category names (ridl §10.2): implicit,
/// standardized, derived — never declared as error-type values. An `error`
/// enum re-declaring any of these draws RIDL-307 (reserved vocabulary).
const STRATUM_2_CATEGORIES: &[&str] = &[
    "INVALID_VALUE",
    "PRECONDITION_FAILED",
    "CONTRACT_BROKEN",
    "UNKNOWN_INTERACTION",
];

/// The `InitValue` child of an interaction node. `EventDef` and `FixedDef`
/// admit no init in the reference grammar, so the generated AST carries no
/// accessor — the lenient parse still holds the node as a direct child.
fn init_value_child(node: &ridl_syntax::SyntaxNode) -> Option<ast::InitValue> {
    node.children().find_map(ast::InitValue::cast)
}

/// The backing class of a type's backing, without emitting diagnostics (unlike
/// [`Checker::lower_backing`]). A unit backing is float-classed (§5.1); an
/// absent or malformed backing is `Unknown`.
fn backing_class(backing: Option<ast::Backing>) -> BackingClass {
    match backing {
        None => BackingClass::Unknown,
        Some(ast::Backing::Primitive(node)) => primitive_of(&node).1,
        Some(ast::Backing::Unit(_)) => BackingClass::Float,
    }
}

/// The IR primitive and backing class of a `PrimitiveType` node.
fn primitive_of(node: &ast::PrimitiveType) -> (v2::PrimitiveType, BackingClass) {
    if node.boolean_token().is_some() {
        (v2::PrimitiveType::Boolean, BackingClass::Boolean)
    } else if node.integer_token().is_some() {
        (v2::PrimitiveType::Integer, BackingClass::Integer)
    } else if node.float_token().is_some() {
        (v2::PrimitiveType::Float, BackingClass::Float)
    } else if node.string_token().is_some() {
        (v2::PrimitiveType::String, BackingClass::Str)
    } else if node.bytes_token().is_some() {
        (v2::PrimitiveType::Bytes, BackingClass::Bytes)
    } else {
        (v2::PrimitiveType::Unspecified, BackingClass::Unknown)
    }
}

fn init_primitive_class(primitive: i32) -> BackingClass {
    match v2::PrimitiveType::try_from(primitive).ok() {
        Some(v2::PrimitiveType::Boolean) => BackingClass::Boolean,
        Some(v2::PrimitiveType::Integer) => BackingClass::Integer,
        Some(v2::PrimitiveType::Float) => BackingClass::Float,
        Some(v2::PrimitiveType::String) => BackingClass::Str,
        Some(v2::PrimitiveType::Bytes) => BackingClass::Bytes,
        _ => BackingClass::Unknown,
    }
}

fn primitive_noun(class: BackingClass) -> &'static str {
    match class {
        BackingClass::Boolean => "boolean",
        BackingClass::Integer => "integer",
        BackingClass::Float => "float",
        BackingClass::Str => "string",
        BackingClass::Bytes => "bytes",
        BackingClass::Unknown => "unknown",
    }
}

/// The backing class a primitive keyword names.
fn primitive_keyword_class(keyword: &str) -> Option<BackingClass> {
    match keyword {
        "boolean" => Some(BackingClass::Boolean),
        "integer" => Some(BackingClass::Integer),
        "float" => Some(BackingClass::Float),
        "string" => Some(BackingClass::Str),
        "bytes" => Some(BackingClass::Bytes),
        _ => None,
    }
}

/// If the path is a single primitive keyword (`integer`, `string`, …), the
/// keyword text. Primitive keywords parse as path segments in arm position
/// (the grammar has no primitive production there).
fn primitive_path_keyword(path: &ast::PathType) -> Option<String> {
    let qualified = path.qualified_name()?;
    let tokens: Vec<_> = qualified
        .syntax()
        .children_with_tokens()
        .filter_map(|element| element.into_token())
        .filter(|token| !token.kind().is_trivia())
        .collect();
    match tokens.as_slice() {
        [token]
            if matches!(
                token.kind(),
                SyntaxKind::BooleanKw
                    | SyntaxKind::IntegerKw
                    | SyntaxKind::FloatKw
                    | SyntaxKind::StringKw
                    | SyntaxKind::BytesKw
            ) =>
        {
            Some(token.text().to_string())
        }
        _ => None,
    }
}

/// Whether a declaration's `{ }` body parsed: it is closed and holds no
/// error node. A body that did not is not reported as empty, because the
/// parser has already reported it.
fn body_parsed(decl: &ridl_syntax::SyntaxNode) -> bool {
    decl.children_with_tokens()
        .any(|element| element.kind() == SyntaxKind::RBrace)
        && !decl
            .descendants()
            .any(|node| node.kind() == SyntaxKind::ErrorNode)
}

/// The written limits of a length or count bound.
struct LengthLimits {
    min: Option<ast::Literal>,
    max: Option<ast::Literal>,
    /// Written with `..`, and not as the single length `[N]`.
    range: bool,
    /// The bound as written, without the brackets.
    span: TextRange,
}

impl LengthLimits {
    fn of_bound(bound: &ast::Bound) -> Self {
        Self {
            min: bound.min(),
            max: bound.max(),
            range: bound.dotdot_token().is_some(),
            span: bound.syntax().text_range(),
        }
    }

    /// The length bound of a `string`/`bytes` constraint. The parser gives an
    /// open-ended range (`[n..]`, `[..n]`), a range with a float limit and a
    /// range with a `step` clause the shape of a value range, with no `Bound`
    /// node, so those limits are read from the constraint itself. A `step`
    /// clause is not part of the limits or of their span;
    /// [`Checker::lower_len_scalar`] refuses it.
    fn of_constraint(constraint: &ast::Constraint) -> Option<Self> {
        if let Some(bound) = constraint.len() {
            return Some(Self::of_bound(&bound));
        }
        let (min, max) = (constraint.min(), constraint.max());
        if min.is_none() && max.is_none() {
            return None;
        }
        let span = constraint
            .syntax()
            .children_with_tokens()
            .take_while(|element| element.kind() != SyntaxKind::StepKw)
            .filter(|element| matches!(element.kind(), SyntaxKind::Literal | SyntaxKind::DotDot))
            .map(|element| element.text_range())
            .reduce(TextRange::cover)?;
        Some(Self {
            min,
            max,
            range: true,
            span,
        })
    }
}

fn lower_reserved(entry: &ast::ReservedEntry, ordinal: u32) -> v2::Reserved {
    let name = member_name(entry.name());
    let value = entry
        .literal()
        .and_then(|literal| match literal_kind(&literal) {
            LitKind::Number { value } => exact_to_i64(&value),
            _ => None,
        });
    v2::Reserved {
        ordinal,
        name,
        value,
    }
}

fn kind_noun(kind: SymbolKind) -> &'static str {
    match kind {
        SymbolKind::Type => "type",
        SymbolKind::Const => "constant",
        SymbolKind::Struct => "struct",
        SymbolKind::Enum => "enum",
        SymbolKind::EnumSet => "enumset",
        SymbolKind::Union => "union",
        SymbolKind::Interface => "interface",
        SymbolKind::Service => "service",
    }
}

fn kind_article(kind: SymbolKind) -> &'static str {
    match kind {
        SymbolKind::Enum | SymbolKind::EnumSet | SymbolKind::Interface => "an",
        _ => "a",
    }
}

/// The negation of the shared range-membership rule ([`scalar::range_accepts`]),
/// which the property runner drives its corpora against. The rule lives
/// in one place so that a bug in it surfaces there rather than being
/// reimplemented identically on both sides.
fn out_of_bounds(value: &ExactValue, min: Option<&ExactValue>, max: Option<&ExactValue>) -> bool {
    !crate::scalar::range_accepts(value, min, max)
}

fn render_bound(bound: Option<&ExactValue>) -> String {
    bound
        .map(ExactValue::to_decimal_string)
        .unwrap_or_else(|| "..".to_string())
}

fn exact_is_positive(value: &ExactValue) -> bool {
    value.0.numer().sign() == num_bigint::Sign::Plus
}

fn exact_to_u64(value: &ExactValue) -> Option<u64> {
    if !value.0.is_integer() {
        return None;
    }
    u64::try_from(value.0.to_integer()).ok()
}

fn exact_to_i64(value: &ExactValue) -> Option<i64> {
    if !value.0.is_integer() {
        return None;
    }
    i64::try_from(value.0.to_integer()).ok()
}

/// Lowers a resolved [`timing::TimingSpec`] to its IR `Timing` (ADR-0008
/// decision 12): the mode discriminator, the exact-decimal microsecond bound
/// strings (an unset half-open side stays `None`), and the default-applied flag.
fn lower_timing_spec(spec: timing::TimingSpec) -> v2::Timing {
    let mode = match spec.mode {
        timing::TimingMode::StrictPeriodic => v2::TimingMode::StrictPeriodic,
        timing::TimingMode::Range => v2::TimingMode::Range,
    };
    v2::Timing {
        mode: mode as i32,
        min_us: spec.min_us.map(|value| value.to_decimal_string()),
        max_us: spec.max_us.map(|value| value.to_decimal_string()),
        default_applied: spec.default_applied,
    }
}

/// Whether `value` lies outside `[-2^63..2^63-1]`, the domain of an integer
/// (typl §4.2). `ExactValue` is exact, so this holds for any magnitude.
pub(crate) fn outside_int64(value: &ExactValue) -> bool {
    !crate::scalar::range_accepts(value, Some(&int64_edge(false)), Some(&int64_edge(true)))
}

/// The int64 domain edge an omitted bound defaults to (§5.5).
fn int64_edge(upper: bool) -> ExactValue {
    let text = if upper {
        i64::MAX.to_string()
    } else {
        i64::MIN.to_string()
    };
    ExactValue::parse(&text).expect("the int64 edge is a valid decimal")
}

#[cfg(test)]
mod tests {
    use super::*;
    use ridl_core::TimingDefaults;
    use ridl_core::db::RidlDatabase;
    use ridl_core::package::{PackageLock, PackageOrigin, service_catalog};
    use ridl_core::std_lib::std_package;
    use rowan::TextSize;
    use std::collections::BTreeMap;

    /// The typl reference Appendix B example, verbatim.
    const APPENDIX_B: &str = include_str!("../fixtures/appendix_b.typl");

    #[test]
    fn provisional_order_places_an_interface_before_a_service_with_the_same_name() {
        let mut keys = [
            LockKey::Service("doors".into()),
            LockKey::Interface("doors".into()),
        ];
        sort_provisional(&mut keys);
        assert_eq!(
            keys,
            [
                LockKey::Interface("doors".into()),
                LockKey::Service("doors".into())
            ]
        );
    }

    #[test]
    fn number_unit_places_an_interface_before_a_service_with_the_same_name() {
        let service_package = v2::Package {
            name: "u.services".into(),
            unit: "u".into(),
            services: vec![v2::Service {
                name: "doors".into(),
                shapes: vec![v2::ServiceShape {
                    kind: Some(v2::service_shape::Kind::Inline(v2::Interface::default())),
                }],
                ..Default::default()
            }],
            ..Default::default()
        };
        let interface_package = v2::Package {
            name: "u".into(),
            interfaces: vec![v2::Interface {
                name: "doors".into(),
                ..Default::default()
            }],
            ..Default::default()
        };
        // The service is visited first, so a name-only stable sort keeps it first.
        let numbering = number_unit("u", None, &[&service_package, &interface_package]);
        assert_eq!(numbering.numbers.len(), 2);
        assert_eq!(
            numbering.numbers[&LockKey::Interface("doors".into())],
            (1, true)
        );
        assert_eq!(
            numbering.numbers[&LockKey::Service("doors".into())],
            (2, true)
        );
        assert!(numbering.any_provisional);
    }

    fn package(db: &RidlDatabase, name: &str, text: &str) -> Package {
        let file = InputFile::new(
            db,
            format!("{}.typl", name.replace('.', "/")),
            text.to_string(),
        );
        Package::new(
            db,
            name.to_string(),
            name.to_string(),
            vec![file],
            PackageOrigin::WorkspaceMember,
            BTreeMap::new(),
            TimingDefaults::default(),
            None,
        )
    }

    /// Checks a single-package workspace.
    fn check_source(name: &str, text: &str) -> CheckedPackage {
        let mut db = RidlDatabase::default();
        let std = std_package(&mut db);
        let pkg = package(&db, name, text);
        let ws = Workspace::new(&db, vec![pkg], BTreeMap::new());
        check_package(&db, ws, pkg, std)
    }

    /// A contract past the parser's height bound is not type-checked: the
    /// parser kept the first 128 levels and put the rest flat in an
    /// ErrorNode, so the prefix — a sum whose `== 1` was cut off — is not
    /// the author's expression, and FORM-102 is the whole diagnosis
    /// (driftsys/ridl#346).
    #[test]
    fn a_contract_the_parser_truncated_draws_no_false_ridl_306() {
        let chain = vec!["a"; 300].join(" + ");
        // A `require` whose ErrorNode is a direct child of the attribute, one
        // whose ErrorNode sits inside a group, and an `ensure` on a query.
        let clauses = [
            format!("command c(a: N) [ require {chain} == 1 ] @[..50ms]"),
            format!("command c(a: N) [ require ({chain} == 1) ] @[..50ms]"),
            format!("query q(a: N): N [ ensure {chain} == result ] @[..50ms]"),
        ];
        for clause in clauses {
            let source =
                format!("package app\ntype N : integer [0..10]\ninterface I {{\n  {clause}\n}}\n");
            let parse = ridl_syntax::parse(&source, Profile::Ridl);
            assert_eq!(
                parse
                    .errors()
                    .iter()
                    .map(|error| error.code)
                    .collect::<Vec<_>>(),
                vec!["FORM-102"],
                "{clause}",
            );
            // The checker's own diagnostics exclude the parse errors, which
            // are reported by the front end; here it must add nothing.
            let checked = check_ridl("app", &source);
            assert_eq!(codes(&checked), Vec::<&str>::new(), "{clause}");
        }
    }

    /// The checker diagnostic codes, in order, without TYPL-406
    /// (`missing-docs`): most fixtures here have no docs, and a test of the
    /// lint itself reads [`codes_all`].
    fn codes(checked: &CheckedPackage) -> Vec<&str> {
        codes_all(checked)
            .into_iter()
            .filter(|code| *code != "TYPL-406")
            .collect()
    }

    /// The codes of the resolver's diagnostics for a single-package workspace
    /// whose one file is a `.ridl` file: the declaration clashes (TYPL-009)
    /// are the resolver's, not the checker's.
    fn resolver_codes(name: &str, text: &str) -> Vec<String> {
        let mut db = RidlDatabase::default();
        let std = std_package(&mut db);
        let pkg = ridl_package(&db, name, text);
        let ws = Workspace::new(&db, vec![pkg], BTreeMap::new());
        resolve_package(&db, ws, pkg, std)
            .diagnostics
            .iter()
            .map(|diagnostic| diagnostic.code.as_str().to_string())
            .collect()
    }

    /// The codes of `checked`'s errors, warnings left out.
    fn errors(checked: &CheckedPackage) -> Vec<&str> {
        checked
            .diagnostics
            .iter()
            .filter(|diagnostic| diagnostic.severity == Severity::Error)
            .map(|diagnostic| diagnostic.code.as_str())
            .collect()
    }

    /// `checked` without its TYPL-406 (`missing-docs`) diagnostics, for a
    /// test that reads `diagnostics` directly on a fixture with no docs.
    fn without_missing_docs(mut checked: CheckedPackage) -> CheckedPackage {
        checked
            .diagnostics
            .retain(|diagnostic| diagnostic.code != DiagCode::TYPL_406);
        checked
    }

    /// Every checker diagnostic code, in order, TYPL-406 included.
    fn codes_all(checked: &CheckedPackage) -> Vec<&str> {
        checked
            .diagnostics
            .iter()
            .map(|diagnostic| diagnostic.code.as_str())
            .collect()
    }

    /// The declaration named `name`, or a panic naming what is there.
    fn decl<'a>(checked: &'a CheckedPackage, name: &str) -> &'a v2::Decl {
        checked
            .ir
            .decls
            .iter()
            .find(|decl| decl.name == name)
            .unwrap_or_else(|| {
                panic!(
                    "no decl `{name}`; have: {:?}",
                    checked.ir.decls.iter().map(|d| &d.name).collect::<Vec<_>>()
                )
            })
    }

    fn type_def<'a>(checked: &'a CheckedPackage, name: &str) -> &'a v2::TypeDef {
        let Some(v2::decl::Kind::TypeDef(def)) = &decl(checked, name).kind else {
            panic!("`{name}` is not a type def");
        };
        def
    }

    fn struct_def<'a>(checked: &'a CheckedPackage, name: &str) -> &'a v2::StructDef {
        let Some(v2::decl::Kind::StructDef(def)) = &decl(checked, name).kind else {
            panic!("`{name}` is not a struct def");
        };
        def
    }

    fn enum_def<'a>(checked: &'a CheckedPackage, name: &str) -> &'a v2::EnumDef {
        let Some(v2::decl::Kind::EnumDef(def)) = &decl(checked, name).kind else {
            panic!("`{name}` is not an enum def");
        };
        def
    }

    fn enum_set_def<'a>(checked: &'a CheckedPackage, name: &str) -> &'a v2::EnumSetDef {
        let Some(v2::decl::Kind::EnumSetDef(def)) = &decl(checked, name).kind else {
            panic!("`{name}` is not an enum set def");
        };
        def
    }

    #[test]
    fn open_is_lowered_on_enum_and_enumset() {
        let checked = check_source(
            "p",
            "package p\nopen enum E { A = 0 }\nopen enumset F : E\nenum G { A = 0 }\nenumset H : G\n",
        );
        assert!(enum_def(&checked, "E").open);
        assert!(enum_set_def(&checked, "F").open);
        assert!(!enum_def(&checked, "G").open);
        assert!(!enum_set_def(&checked, "H").open);
    }

    /// A derived enum set carries its own openness, not the one of its
    /// backing enum, in both directions.
    #[test]
    fn a_derived_enum_set_carries_its_own_openness() {
        let checked = check_source(
            "p",
            "package p\nopen enum O { A = 0 }\nenum S { A = 0 }\n\
             open enumset OverStrict : S\nenumset StrictOverOpen : O\n",
        );
        assert!(enum_set_def(&checked, "OverStrict").open);
        assert!(!enum_set_def(&checked, "StrictOverOpen").open);
        assert!(enum_def(&checked, "O").open);
        assert!(!enum_def(&checked, "S").open);
    }

    #[test]
    fn an_open_enum_without_values_is_warned() {
        let empty = check_source("p", "package p\nopen enum E {}\n");
        assert_eq!(codes(&empty), ["TYPL-413"]);
        let named = check_source("p", "package p\nopen enum E { A = 0 }\n");
        assert_eq!(codes(&named), Vec::<&str>::new());
        let strict = check_source("p", "package p\nenum E {}\n");
        assert_eq!(codes(&strict), ["TYPL-227"]);
    }

    /// `reserved` entries are not declared values, so an open enum holding
    /// only those is warned, and an open enum set with no bit is warned the
    /// same way; a strict declaration, and an open set with a bit, are not.
    #[test]
    fn an_open_declaration_without_a_name_is_warned() {
        // Each TYPL-413 is a warning on the name of its declaration.
        let assert_warnings = |text: &str, names: &[&str]| {
            let checked = check_source("p", text);
            assert_eq!(
                codes(&checked),
                vec!["TYPL-413"; names.len()],
                "{:?}",
                checked.diagnostics
            );
            let found: Vec<(Severity, usize, usize)> = checked
                .diagnostics
                .iter()
                .filter(|d| d.code == DiagCode::TYPL_413)
                .map(|d| {
                    (
                        d.severity,
                        usize::from(d.primary.range.start()),
                        usize::from(d.primary.range.end()),
                    )
                })
                .collect();
            let expected: Vec<(Severity, usize, usize)> = names
                .iter()
                .map(|name| {
                    let at = text.find(&format!(" {name} ")).expect("the name") + 1;
                    (Severity::Warning, at, at + name.len())
                })
                .collect();
            assert_eq!(found, expected, "{text}");
        };
        assert_warnings("package p\nopen enum E { reserved 3 }\n", &["E"]);
        assert_warnings("package p\nopen enumset F {}\n", &["F"]);
        assert_warnings(
            "package p\nopen enum E {}\nopen enumset F : E\n",
            &["E", "F"],
        );
        let named = check_source("p", "package p\nopen enumset F { A = 0 }\n");
        assert!(codes(&named).is_empty(), "{:?}", named.diagnostics);
        let strict = check_source("p", "package p\nenumset F {}\n");
        assert!(codes(&strict).is_empty(), "{:?}", strict.diagnostics);
    }

    /// The names an open enum `E` reserves (`UnknownE`, `EValue`) are
    /// package-wide, so a declaration in another file of the package collides
    /// as one in the same file does.
    #[test]
    fn ridl_149_unknown_type_names_collide_across_files_of_one_package() {
        let mut db = RidlDatabase::default();
        let std = std_package(&mut db);
        let files = [
            ("p/a.typl", "package p\nopen enum E { A = 0 }\n"),
            (
                "p/b.typl",
                "package p\nstruct UnknownE {}\nstruct EValue {}\n",
            ),
        ]
        .into_iter()
        .map(|(file_name, text)| InputFile::new(&db, file_name.to_string(), text.to_string()))
        .collect();
        let pkg = Package::new(
            &db,
            "p".to_string(),
            "p".to_string(),
            files,
            PackageOrigin::WorkspaceMember,
            BTreeMap::new(),
            TimingDefaults::default(),
            None,
        );
        let ws = Workspace::new(&db, vec![pkg], BTreeMap::new());
        let checked = check_package(&db, ws, pkg, std);
        assert_eq!(
            codes(&checked),
            vec!["RIDL-149", "RIDL-149"],
            "{:?}",
            checked.diagnostics
        );
        let messages: Vec<&str> = checked
            .diagnostics
            .iter()
            .map(|diagnostic| diagnostic.message.as_str())
            .collect();
        assert!(
            messages.iter().any(|m| m.contains("`UnknownE`")),
            "{messages:?}"
        );
        assert!(
            messages.iter().any(|m| m.contains("`EValue`")),
            "{messages:?}"
        );
    }

    fn union_def<'a>(checked: &'a CheckedPackage, name: &str) -> &'a v2::UnionDef {
        let Some(v2::decl::Kind::UnionDef(def)) = &decl(checked, name).kind else {
            panic!("`{name}` is not a union def");
        };
        def
    }

    // --- the Appendix B golden -------------------------------------------

    /// The full Appendix B package lowers end to end with no diagnostics, and
    /// its IR v2 JSON is pinned as the reviewed golden snapshot.
    #[test]
    fn appendix_b_lowers_clean_end_to_end() {
        let checked = check_source("veh.common", APPENDIX_B);
        let checked = without_missing_docs(checked);
        assert!(
            checked.diagnostics.is_empty(),
            "Appendix B must lower clean, got: {:?}",
            checked.diagnostics,
        );
        assert_eq!(checked.ir.name, "veh.common");
        insta::assert_snapshot!(
            "appendix_b_ir",
            v2::to_json_pretty(&checked.ir).expect("the appendix package serializes as IR JSON")
        );
    }

    /// `fixed_layout` is derived per struct: every field fixed-width and
    /// non-optional, and no tombstone (typl Appendix D, FlatBuffers note).
    #[test]
    fn appendix_b_fixed_layout_is_derived() {
        let checked = check_source("veh.common", APPENDIX_B);
        assert!(struct_def(&checked, "SpeedLimitPayload").fixed_layout);
        assert!(struct_def(&checked, "SensorReading").fixed_layout);
        // DriverProfile has an optional field; SensorFault holds a
        // variable-length Message; SensorBounds holds bounded collections;
        // RawWheelFrame holds a bytes-backed `frame` field, which is not a
        // fixed C ABI even at a fixed length (C2).
        assert!(!struct_def(&checked, "DriverProfile").fixed_layout);
        assert!(!struct_def(&checked, "SensorFault").fixed_layout);
        assert!(!struct_def(&checked, "SensorBounds").fixed_layout);
        assert!(!struct_def(&checked, "RawWheelFrame").fixed_layout);
    }

    /// A struct whose field resolves to a string- or bytes-backed named type is
    /// not fixed_layout, even at a fixed length: those backings carry no fixed C
    /// ABI (C2). A struct of all fixed-width scalars stays fixed_layout.
    #[test]
    fn string_or_bytes_backed_named_field_is_not_fixed_layout() {
        let checked = check_source(
            "veh.common",
            "package veh.common\n\
             type Frame : bytes [8]\n\
             type Tag   : string [4]\n\
             type Speed : km/h [0.0..250.0 step 0.5]\n\
             struct HasBytes  { frame : Frame }\n\
             struct HasString { tag : Tag }\n\
             struct AllScalar { a : Speed b : Speed }\n",
        );
        assert!(!struct_def(&checked, "HasBytes").fixed_layout);
        assert!(!struct_def(&checked, "HasString").fixed_layout);
        assert!(struct_def(&checked, "AllScalar").fixed_layout);
    }

    // --- first-wins lowering (cross-seam fact 2) --------------------------

    /// A duplicate declaration lowers once: the IR carries exactly the first
    /// declaration (the resolver's winner, ADR-0007 decision 6).
    #[test]
    fn duplicate_declaration_lowers_only_the_first() {
        let checked = check_source(
            "app",
            "package app\ntype Speed: km/h [0.0..250.0 step 0.5]\ntype Speed: m/s [0.0..70.0 step 0.5]\n",
        );
        let speeds: Vec<_> = checked
            .ir
            .decls
            .iter()
            .filter(|decl| decl.name == "Speed")
            .collect();
        assert_eq!(speeds.len(), 1, "the duplicate lowers exactly once");
        let Some(v2::decl::Kind::TypeDef(def)) = &speeds[0].kind else {
            panic!("Speed is a type def");
        };
        assert_eq!(
            def.backing.as_ref().unwrap().kind,
            Some(v2::backing::Kind::Unit("km/h".to_string())),
            "the first declaration's unit wins",
        );
        // The TYPL-009 itself is the resolver's diagnostic, not the checker's.
        assert!(
            !codes(&checked).contains(&"TYPL-009"),
            "the checker does not repeat the resolver's TYPL-009",
        );
    }

    // --- backing lowering -------------------------------------------------

    /// A primitive-backed type lowers to `Backing { primitive }` — the old
    /// `unit: "integer"` artifact must not carry into IR v2.
    #[test]
    fn primitive_backing_lowers_to_backing_primitive() {
        let checked = check_source("app", "package app\ntype Counter : integer [0..65535]\n");
        let def = type_def(&checked, "Counter");
        assert_eq!(
            def.backing.as_ref().unwrap().kind,
            Some(v2::backing::Kind::Primitive(
                v2::PrimitiveType::Integer as i32
            )),
        );
        assert_eq!(
            def.width,
            Some(v2::type_def::Width::IntWidth(v2::IntWidth::U16 as i32)),
        );
        let constraint = def.constraint.as_ref().unwrap();
        assert_eq!(constraint.min.as_deref(), Some("0"));
        assert_eq!(constraint.max.as_deref(), Some("65535"));
    }

    /// A unit-backed type lowers to `Backing { unit }` with the canonical
    /// UCUM expression.
    #[test]
    fn unit_backing_lowers_to_canonical_unit() {
        let checked = check_source(
            "app",
            "package app\ntype Speed : km/h [0.0..250.0 step 0.5]\n",
        );
        let def = type_def(&checked, "Speed");
        assert_eq!(
            def.backing.as_ref().unwrap().kind,
            Some(v2::backing::Kind::Unit("km/h".to_string())),
        );
        assert_eq!(
            def.width,
            Some(v2::type_def::Width::FloatWidth(v2::FloatWidth::F32 as i32)),
            "[0.0..250.0 step 0.5] has 501 values and representable bounds",
        );
        let constraint = def.constraint.as_ref().unwrap();
        assert_eq!(constraint.step.as_deref(), Some("0.5"));
    }

    // --- TYPL-101/102/103: missing-constraint warnings (§4) ---------------

    #[test]
    fn typl_101_integer_without_range_warns() {
        let checked = check_source("app", "package app\ntype Counter : integer\n");
        assert_eq!(codes(&checked), vec!["TYPL-101"]);
        assert_eq!(checked.diagnostics[0].severity, Severity::Warning);
        // "no range" derives int64 (§4.2 last row).
        assert_eq!(
            type_def(&checked, "Counter").width,
            Some(v2::type_def::Width::IntWidth(v2::IntWidth::I64 as i32)),
        );
    }

    #[test]
    fn typl_102_float_without_step_warns() {
        let checked = check_source("app", "package app\ntype Gain : float [0.0..1.0]\n");
        assert_eq!(codes(&checked), vec!["TYPL-102"]);
        assert_eq!(checked.diagnostics[0].severity, Severity::Warning);
        // No step: count-based inference falls back to float64 (§4.3).
        assert_eq!(
            type_def(&checked, "Gain").width,
            Some(v2::type_def::Width::FloatWidth(v2::FloatWidth::F64 as i32)),
        );
    }

    /// TYPL-116: the limits are 16,256 characters for `string` and 65,280 bytes
    /// for `bytes`. The limit itself passes and one above it warns, on the
    /// bound, whichever way the bound is written.
    #[test]
    fn typl_116_string_bound_boundary() {
        let checked = check_source("app", "package app\ntype Tag : string [0..16256]\n");
        assert!(codes(&checked).is_empty(), "{:?}", checked.diagnostics);
        let text = "package app\ntype Tag : string [0..16257]\n";
        let checked = check_source("app", text);
        assert_eq!(codes(&checked), vec!["TYPL-116"]);
        let diagnostic = &checked.diagnostics[0];
        assert_eq!(diagnostic.severity, Severity::Warning);
        assert!(
            diagnostic
                .message
                .contains("the largest payload of any kind is 65280 bytes"),
            "{}",
            diagnostic.message
        );
        assert!(
            !diagnostic.message.contains("do not yet enforce")
                && !diagnostic.message.contains("#996"),
            "{}",
            diagnostic.message
        );
        assert!(
            diagnostic.message.contains("16256 characters"),
            "{}",
            diagnostic.message
        );
        let start = usize::from(diagnostic.primary.range.start());
        let end = usize::from(diagnostic.primary.range.end());
        assert_eq!(&text[start..end], "0..16257");
        // The bound is the value the IR carries, unchanged.
        let constraint = type_def(&checked, "Tag").constraint.as_ref().unwrap();
        assert_eq!(constraint.len_max, Some(16257));
    }

    #[test]
    fn typl_116_bytes_bound_boundary() {
        let checked = check_source("app", "package app\ntype Blob : bytes [0..65280]\n");
        assert!(codes(&checked).is_empty(), "{:?}", checked.diagnostics);
        let text = "package app\ntype Blob : bytes [0..65281]\n";
        let checked = check_source("app", text);
        assert_eq!(codes(&checked), vec!["TYPL-116"]);
        let diagnostic = &checked.diagnostics[0];
        assert_eq!(diagnostic.severity, Severity::Warning);
        assert!(
            diagnostic.message.contains("65280 bytes"),
            "{}",
            diagnostic.message
        );
        assert!(
            diagnostic
                .message
                .contains("the largest payload of any kind is 65280 bytes")
                && !diagnostic.message.contains("do not yet enforce")
                && !diagnostic.message.contains("#996")
                && !diagnostic.message.contains("16256"),
            "{}",
            diagnostic.message
        );
        let start = usize::from(diagnostic.primary.range.start());
        let end = usize::from(diagnostic.primary.range.end());
        assert_eq!(&text[start..end], "0..65281");
    }

    /// A fixed length `[N]` and an inline field type are bounds too, and a
    /// string limit is not a bytes limit: 5,000 characters warns, 5,000 bytes
    /// does not.
    #[test]
    fn typl_116_fixed_inline_and_per_type_limits() {
        let checked = check_source("app", "package app\ntype Tag : string [20000]\n");
        assert!(
            codes(&checked).contains(&"TYPL-116"),
            "{:?}",
            checked.diagnostics
        );
        let checked = check_source(
            "app",
            "package app\nstruct S { a: string [0..20000], b: bytes [0..20000] }\n",
        );
        let found: Vec<_> = codes(&checked)
            .into_iter()
            .filter(|code| *code == "TYPL-116")
            .collect();
        assert_eq!(found.len(), 1, "{:?}", checked.diagnostics);
    }

    /// §4.4: a string without explicit bounds warns and the `[0..256]`
    /// default is applied in the IR.
    #[test]
    fn typl_103_string_without_bounds_gets_the_default() {
        let checked = check_source("app", "package app\ntype Tag : string\n");
        assert_eq!(codes(&checked), vec!["TYPL-103"]);
        assert_eq!(checked.diagnostics[0].severity, Severity::Warning);
        let constraint = type_def(&checked, "Tag").constraint.as_ref().unwrap();
        assert_eq!(constraint.len_min, Some(0));
        assert_eq!(constraint.len_max, Some(256));
    }

    // --- TYPL-104/105: range and step validation --------------------------

    #[test]
    fn typl_104_min_greater_than_max() {
        let checked = check_source("app", "package app\ntype Bad : integer [10..5]\n");
        assert_eq!(codes(&checked), vec!["TYPL-104"]);
        assert_eq!(checked.diagnostics[0].severity, Severity::Error);
    }

    #[test]
    fn typl_105_step_on_an_integer_type() {
        let checked = check_source("app", "package app\ntype Bad : integer [0..10 step 2]\n");
        assert_eq!(codes(&checked), vec!["TYPL-105"]);
    }

    /// The T10 review fact: `1` and `1.0` are one `ExactValue`, so the
    /// integer-form step on a float type is detected from the raw CST token,
    /// never from the decimal rendering.
    #[test]
    fn typl_105_integer_form_step_on_a_float_type() {
        let checked = check_source("app", "package app\ntype Bad : float [0.0..10.0 step 1]\n");
        assert_eq!(codes(&checked), vec!["TYPL-105"]);
        // The float-form spelling of the same value is fine.
        let ok = check_source("app", "package app\ntype Ok : float [0.0..10.0 step 1.0]\n");
        assert!(codes(&ok).is_empty(), "got: {:?}", ok.diagnostics);
    }

    #[test]
    fn typl_105_non_positive_and_oversized_steps() {
        let zero = check_source(
            "app",
            "package app\ntype Bad : float [0.0..10.0 step 0.0]\n",
        );
        assert_eq!(codes(&zero), vec!["TYPL-105"]);
        let large = check_source(
            "app",
            "package app\ntype Bad : float [0.0..10.0 step 20.0]\n",
        );
        assert_eq!(codes(&large), vec!["TYPL-105"]);
    }

    // --- TYPL-108/109: const values and declared inits --------------------

    #[test]
    fn typl_108_const_value_outside_its_type_range() {
        let checked = check_source(
            "app",
            "package app\ntype Speed: km/h [0.0..250.0 step 0.5]\nconst TOO_FAST: Speed = 300.0\n",
        );
        assert_eq!(codes(&checked), vec!["TYPL-108"]);
        assert!(checked.diagnostics[0].message.contains("TOO_FAST"));
        assert!(checked.diagnostics[0].message.contains("Speed"));
        // The value is representable, so the const still lowers.
        let Some(v2::decl::Kind::ConstDef(def)) = &decl(&checked, "TOO_FAST").kind else {
            panic!("TOO_FAST is a const def");
        };
        assert_eq!(def.value, "300");
        assert_eq!(def.type_ref.as_deref(), Some("Speed"));
    }

    #[test]
    fn typl_109_declared_init_outside_the_range() {
        let checked = check_source(
            "app",
            "package app\ntype Speed: km/h [0.0..250.0 step 0.5] = 300.0\n",
        );
        assert_eq!(codes(&checked), vec!["TYPL-109"]);
        // The declared init still lowers; the diagnostic marks the failure.
        let def = type_def(&checked, "Speed");
        assert_eq!(def.declared_init.as_deref(), Some("300"));
        assert_eq!(
            def.init,
            Some(v2::InitValue {
                derivable: true,
                value: Some("300".to_string()),
            }),
        );
    }

    /// A valid declared init lowers into `InitValue`; a declaration without one
    /// derives its init from the §5.8 table while keeping
    /// `declared_init` absent.
    #[test]
    fn declared_init_lowers_and_underived_init_is_derived() {
        let checked = check_source(
            "app",
            "package app\ntype Speed: km/h [0.0..250.0 step 0.5] = 0.0\ntype Gain: float [0.0..1.0 step 0.01]\n",
        );
        assert!(codes(&checked).is_empty(), "got: {:?}", checked.diagnostics);
        assert_eq!(
            type_def(&checked, "Speed").init,
            Some(v2::InitValue {
                derivable: true,
                value: Some("0".to_string()),
            }),
        );
        // Gain declares no init, so it derives `0` (within `[0.0..1.0]`) —
        // rendered as the canonical `0` — with `declared_init` still absent.
        assert_eq!(
            type_def(&checked, "Gain").init,
            Some(v2::InitValue {
                derivable: true,
                value: Some("0".to_string()),
            }),
        );
        assert_eq!(type_def(&checked, "Gain").declared_init, None);
    }

    /// A bound written as an undefined constant defers the width — a definite
    /// width would flip once the constant resolves — and now also reports the
    /// unknown constant (the T13 bound-diagnostic closure). §16.2 defines no
    /// bound-specific code, so the message is the T6 codeless unknown-reference
    /// shape.
    #[test]
    fn written_but_unresolved_bound_defers_and_reports() {
        let checked = check_source("app", "package app\ntype X : integer [0..TYPO]\n");
        let checked = without_missing_docs(checked);
        let def = type_def(&checked, "X");
        assert_eq!(
            def.width, None,
            "no definite width from an unresolved bound"
        );
        let constraint = def.constraint.as_ref().unwrap();
        assert_eq!(constraint.min.as_deref(), Some("0"));
        assert_eq!(
            constraint.max, None,
            "the unresolved bound lowers as absent"
        );
        assert_eq!(checked.diagnostics.len(), 1);
        assert!(
            checked.diagnostics[0].code.is_empty(),
            "no §16 code for a bound const"
        );
        assert_eq!(
            checked.diagnostics[0].message,
            "unknown constant `TYPO` in range bound",
        );

        // The float path has the same shape.
        let float = check_source("app", "package app\ntype Y : float [0.0..TYPO step 0.5]\n");
        assert_eq!(type_def(&float, "Y").width, None);
        assert_eq!(codes(&float), vec![""], "got: {:?}", float.diagnostics);
        assert!(float.diagnostics[0].message.contains("TYPO"));
    }

    /// A chained bound supplies the value for width inference. A cycle
    /// draws TYPL-108 at the declaration and one error at the bound.
    #[test]
    fn chained_constant_bound_resolves_and_cycle_is_guarded() {
        let chained = check_source(
            "app",
            "package app\nconst BASE = 255\nconst MAX = BASE\ntype X : integer [0..MAX]\n",
        );
        assert!(
            codes(&chained).is_empty(),
            "the chained const resolves, got: {:?}",
            chained.diagnostics,
        );
        assert_eq!(
            type_def(&chained, "X").width,
            Some(v2::type_def::Width::IntWidth(v2::IntWidth::U8 as i32)),
            "[0..255] via the const chain derives uint8",
        );

        // A self-referential constant must not loop; the bound reports it once.
        let cyclic = check_source(
            "app",
            "package app\nconst LOOP = LOOP\ntype Y : integer [0..LOOP]\n",
        );
        assert_eq!(
            codes(&cyclic),
            vec!["TYPL-108", ""],
            "got: {:?}",
            cyclic.diagnostics
        );
        assert!(cyclic.diagnostics[0].message.contains("LOOP"));
        assert_eq!(type_def(&cyclic, "Y").width, None);
    }

    /// A range bound that references a non-numeric constant is TYPL-105.
    #[test]
    fn non_numeric_constant_bound_borrows_typl_105() {
        let checked = check_source(
            "app",
            "package app\nconst FLAG = true\ntype X : integer [0..FLAG]\n",
        );
        assert_eq!(codes(&checked), vec!["TYPL-105"]);
        assert!(checked.diagnostics[0].message.contains("FLAG"));
        assert_eq!(type_def(&checked, "X").width, None);
    }

    /// §5.5: a bound genuinely omitted from source still takes the
    /// widest-value default and derives a width.
    #[test]
    fn omitted_bound_still_defaults_to_the_int64_edge() {
        let checked = check_source("app", "package app\ntype X : integer [0..]\n");
        assert!(codes(&checked).is_empty(), "got: {:?}", checked.diagnostics);
        assert_eq!(
            type_def(&checked, "X").width,
            Some(v2::type_def::Width::IntWidth(v2::IntWidth::U64 as i32)),
            "[0..] fills the open side with the int64 edge and derives uint64",
        );
    }

    // --- TYPL-110/111: units and the int64 domain -------------------------

    #[test]
    fn typl_110_unknown_unit() {
        let checked = check_source("app", "package app\ntype X : xyz [0.0..1.0 step 0.1]\n");
        assert_eq!(codes(&checked), vec!["TYPL-110"]);
    }

    #[test]
    fn typl_111_integer_range_outside_int64() {
        let checked = check_source(
            "app",
            "package app\ntype X : integer [0..9223372036854775808]\n",
        );
        assert_eq!(codes(&checked), vec!["TYPL-111"]);
        assert_eq!(
            type_def(&checked, "X").width,
            None,
            "no width fits a range outside the int64 domain",
        );
    }

    // --- unknown type references (T6 description-first shape) ----

    #[test]
    fn unknown_type_reference_keeps_the_description_first_shape() {
        let checked = check_source("app", "package app\nconst X: Missing = 1.0\n");
        let checked = without_missing_docs(checked);
        assert_eq!(checked.diagnostics.len(), 1);
        assert_eq!(codes(&checked), vec!["TYPL-011"]);
        assert_eq!(
            checked.diagnostics[0].message,
            "unknown type name `Missing`",
        );
    }

    #[test]
    fn type_reference_naming_a_const_is_description_first() {
        let checked = check_source(
            "app",
            "package app\ntype Speed: km/h [0.0..250.0 step 0.5]\nconst MAX_SPEED: Speed = 250.0\nconst A: MAX_SPEED = 1.0\n",
        );
        let checked = without_missing_docs(checked);
        assert_eq!(checked.diagnostics.len(), 1);
        assert!(checked.diagnostics[0].code.is_empty());
        assert_eq!(
            checked.diagnostics[0].message,
            "expected a type, but `MAX_SPEED` names a constant",
        );
    }

    // --- TYPL-201/202: collection bounds ----------------------------------

    #[test]
    fn typl_201_array_without_bounds() {
        let checked = check_source(
            "app",
            "package app\ntype Speed: km/h [0.0..250.0 step 0.5]\nstruct S { xs : [Speed] }\n",
        );
        assert!(
            codes(&checked).contains(&"TYPL-201"),
            "got: {:?}",
            checked.diagnostics,
        );
    }

    #[test]
    fn typl_202_map_without_bounds() {
        let checked = check_source("app", "package app\nstruct S { m : [Label : Name] }\n");
        assert!(
            codes(&checked).contains(&"TYPL-202"),
            "got: {:?}",
            checked.diagnostics,
        );
    }

    // --- TYPL-203: enum values --------------------------------------------

    #[test]
    fn typl_203_duplicate_enum_value() {
        let checked = check_source("app", "package app\nenum E { A = 0, B = 0 }\n");
        assert_eq!(codes(&checked), vec!["TYPL-203"]);
    }

    // --- TYPL-204: union arm shape ----------------------------------------

    #[test]
    fn typl_204_union_arm_with_primitive() {
        let checked = check_source(
            "app",
            "package app\nerror struct Fault { code : Counter }\ntype Counter : integer [0..255]\nunion U { ok : integer, err : Fault }\n",
        );
        assert_eq!(codes(&checked), vec!["TYPL-204"]);
    }

    // --- TYPL-206: recursive composites -----------------------------------

    #[test]
    fn typl_206_direct_recursion() {
        let checked = check_source("app", "package app\nstruct S { next : S }\n");
        assert_eq!(codes(&checked), vec!["TYPL-206"]);
    }

    #[test]
    fn typl_206_transitive_recursion() {
        let checked = check_source(
            "app",
            "package app\nstruct S { t : T }\nstruct T { s : [S; 4] }\n",
        );
        // Both composites sit on the cycle, so each reports once — exactly
        // two TYPL-206, nothing else.
        assert_eq!(
            codes(&checked),
            vec!["TYPL-206", "TYPL-206"],
            "got: {:?}",
            checked.diagnostics,
        );
    }

    /// The reviewer's qualified-ref-only cross-package cycle: no imports, so
    /// the resolver's TYPL-004 (import-edge walk) cannot see it — the
    /// composite-reference DFS must.
    #[test]
    fn typl_206_cross_package_qualified_cycle() {
        let mut db = RidlDatabase::default();
        let std = std_package(&mut db);
        let a = package(&db, "a", "package a\nstruct S { x : b.T }\n");
        let b = package(&db, "b", "package b\nstruct T { y : a.S }\n");
        let ws = Workspace::new(&db, vec![a, b], BTreeMap::new());

        let checked = check_package(&db, ws, a, std);
        assert_eq!(codes(&checked), vec!["TYPL-206"]);
    }

    // --- TYPL-207 + the bit-position domain -------------------------------

    #[test]
    fn typl_207_duplicate_enumset_bits() {
        let checked = check_source("app", "package app\nenumset W { A = 0, B = 0 }\n");
        assert_eq!(codes(&checked), vec!["TYPL-207"]);
    }

    // --- TYPL-218: exact duplicate enumset bit name (issue #565) ----------

    /// The reproduction from driftsys/ridl#565: two bits named `A` with
    /// distinct positions passed the checker, because TYPL-207 compares the
    /// positions only, and the Rust backend emitted two associated consts
    /// named `A`. The primary span is the repeat, and the label points at
    /// the first declaration, as TYPL-215, TYPL-216 and TYPL-217 report.
    #[test]
    fn typl_218_two_enumset_bits_with_the_same_name_are_refused() {
        let source = "package app\nenumset W { A = 0, A = 1 }\n";
        let checked = check_source("app", source);
        assert_eq!(
            codes(&checked),
            vec!["TYPL-218"],
            "got: {:?}",
            checked.diagnostics
        );
        let first = source.find("A =").expect("the first bit is in the source");
        let second = source
            .rfind("A =")
            .expect("the second bit is in the source");
        let diagnostic = &checked.diagnostics[0];
        assert!(diagnostic.message.contains("`A`"));
        assert_eq!(usize::from(diagnostic.primary.range.start()), second);
        assert_eq!(usize::from(diagnostic.primary.range.end()), second + 1);
        assert_eq!(usize::from(diagnostic.labels[0].span.range.start()), first);
        assert_eq!(
            usize::from(diagnostic.labels[0].span.range.end()),
            first + 1
        );
    }

    /// Every repeat is reported against the first declaration, so the map
    /// keeps the first span and a later repeat does not replace it.
    #[test]
    fn typl_218_reports_every_repeat_against_the_first_declaration() {
        let source = "package app\nenumset W { A = 0, A = 1, A = 2 }\n";
        let checked = check_source("app", source);
        let checked = without_missing_docs(checked);
        assert_eq!(codes(&checked), vec!["TYPL-218", "TYPL-218"]);
        let first = source.find("A =").expect("the first bit is in the source");
        for diagnostic in &checked.diagnostics {
            assert_eq!(usize::from(diagnostic.labels[0].span.range.start()), first);
        }
    }

    /// The name check does not depend on the positions: a repeat whose
    /// position is also a repeat draws TYPL-218 beside TYPL-207, so one edit
    /// pass sees both errors.
    #[test]
    fn typl_218_is_reported_beside_typl_207() {
        let checked = check_source("app", "package app\nenumset W { A = 0, A = 0 }\n");
        assert_eq!(codes(&checked), vec!["TYPL-218", "TYPL-207"]);
    }

    /// A bit whose position is not an integer draws TYPL-219 and does not
    /// lower, but its name is still declared, so a later bit with the same
    /// name draws TYPL-218. Only TYPL-218's presence is asserted here;
    /// TYPL-219 has its own tests.
    #[test]
    fn typl_218_counts_a_bit_whose_position_is_not_an_integer() {
        for position in ["\"x\"", "1.5"] {
            let source = format!("package app\nenumset W {{ A = {position}, A = 1 }}\n");
            let checked = check_source("app", &source);
            assert!(
                codes(&checked).contains(&"TYPL-218"),
                "{position}: got: {:?}",
                checked.diagnostics
            );
        }
    }

    /// The duplicate is reported, not dropped: both bits still lower, so the
    /// message claims no winner. Asserted over the IR, because no diagnostic
    /// can show it.
    #[test]
    fn typl_218_reports_the_duplicate_without_dropping_it() {
        let checked = check_source("app", "package app\nenumset W { A = 0, A = 1 }\n");
        assert_eq!(codes(&checked), vec!["TYPL-218"]);
        let Some(v2::decl::Kind::EnumSetDef(def)) = &decl(&checked, "W").kind else {
            panic!("W is an enumset def");
        };
        let bits: Vec<(&str, i64)> = def
            .bits
            .iter()
            .map(|bit| (bit.name.as_str(), bit.value))
            .collect();
        assert_eq!(bits, vec![("A", 0), ("A", 1)]);
    }

    /// Bits whose names differ only in case are distinct names: the Rust
    /// backend emits a bit's const under its source spelling, changing only
    /// a name that is a Rust path keyword (`self`, `Self`, `super`, `crate`),
    /// so `a` and `A` do not collide and draw nothing.
    #[test]
    fn typl_218_does_not_fire_for_names_that_differ_in_case() {
        let checked = check_source("app", "package app\nenumset W { a = 0, A = 1 }\n");
        assert!(codes(&checked).is_empty(), "got: {:?}", checked.diagnostics);
    }

    /// The rule is per enumset: two enumsets in one package may each declare
    /// a bit with the same name.
    #[test]
    fn typl_218_does_not_fire_across_two_enumsets() {
        let checked = check_source(
            "app",
            "package app\nenumset V { A = 0 }\nenumset W { A = 0 }\n",
        );
        assert!(codes(&checked).is_empty(), "got: {:?}", checked.diagnostics);
    }

    /// The derived form copies its bits from the backing enum, where a
    /// repeated name is TYPL-216's. The enumset draws no second report.
    #[test]
    fn typl_218_does_not_fire_for_a_derived_enumset() {
        let checked = check_source(
            "app",
            "package app\nenum E { A = 0, A = 1 }\nenumset W : E\n",
        );
        assert_eq!(codes(&checked), vec!["TYPL-216"]);
    }

    /// `enumset_width` saturates past bit 63 with no error (the T10 review
    /// fact); the checker rejects the position itself — int64 domain.
    #[test]
    fn enumset_bit_past_63_is_typl_111() {
        let checked = check_source("app", "package app\nenumset W { A = 64 }\n");
        assert_eq!(codes(&checked), vec!["TYPL-111"]);
    }

    // --- TYPL-219: an enumset bit position that is not an integer ----------

    /// The reproduction from driftsys/ridl#579: a string and a fractional
    /// position passed the checker with no diagnostic, and both bits were
    /// left out of the IR. Each bit now draws TYPL-219 on its position.
    #[test]
    fn typl_219_the_issue_reproduction_is_refused() {
        let source = "package app\nenumset W {\n  A = \"x\"\n  B = 1.5\n}\n";
        let checked = check_source("app", source);
        assert_eq!(
            codes(&checked),
            vec!["TYPL-219", "TYPL-219"],
            "got: {:?}",
            checked.diagnostics
        );
        for (diagnostic, (name, position)) in checked
            .diagnostics
            .iter()
            .zip([("A", "\"x\""), ("B", "1.5")])
        {
            let start = source
                .find(position)
                .expect("the position is in the source");
            assert_eq!(usize::from(diagnostic.primary.range.start()), start);
            assert_eq!(
                usize::from(diagnostic.primary.range.end()),
                start + position.len()
            );
            assert!(
                diagnostic.message.contains(&format!("`{name}`")),
                "{}",
                diagnostic.message
            );
        }
    }

    /// Each literal form that is not a number with an integer value draws
    /// TYPL-219, and only TYPL-219: a string, a boolean, a fraction of either sign, a regex,
    /// and a constant reference, which is refused even when the constant is an
    /// integer, as the enum path refuses it under TYPL-203.
    #[test]
    fn typl_219_refuses_every_position_that_is_not_an_integer() {
        for position in ["\"x\"", "1.5", "-1.5", "true", "false", "/x/", "LIMIT"] {
            let source =
                format!("package app\nconst LIMIT : integer = 1\nenumset W {{ A = {position} }}\n");
            let checked = check_source("app", &source);
            assert_eq!(
                codes(&checked),
                vec!["TYPL-219"],
                "{position}: got: {:?}",
                checked.diagnostics
            );
        }
    }

    /// `1.0` is an integer value written in decimal form, so it is a valid
    /// position and draws nothing, as the enum path accepts it.
    #[test]
    fn typl_219_accepts_an_integer_written_with_a_fraction_of_zero() {
        let checked = check_source("app", "package app\nenumset W { A = 1.0 }\n");
        assert!(codes(&checked).is_empty(), "got: {:?}", checked.diagnostics);
        let Some(v2::decl::Kind::EnumSetDef(def)) = &decl(&checked, "W").kind else {
            panic!("W is an enumset def");
        };
        let bits: Vec<(&str, i64)> = def
            .bits
            .iter()
            .map(|bit| (bit.name.as_str(), bit.value))
            .collect();
        assert_eq!(bits, vec![("A", 1)]);
    }

    /// The diagnostics of `checked` as `(code, spanned source text)` pairs.
    fn spanned_codes<'a>(checked: &'a CheckedPackage, source: &'a str) -> Vec<(&'a str, &'a str)> {
        checked
            .diagnostics
            .iter()
            .filter(|d| d.severity == Severity::Error)
            .map(|d| {
                (
                    d.code.as_str(),
                    &source
                        [usize::from(d.primary.range.start())..usize::from(d.primary.range.end())],
                )
            })
            .collect()
    }

    /// An integer constant is an `int64` (typl §4.2), so a value outside that
    /// domain is TYPL-108, whether written directly, through a constant, or
    /// typed by a named integer type. The `int64` edges are accepted.
    #[test]
    fn an_integer_constant_outside_int64_is_typl_108() {
        for value in ["9223372036854775808", "-9223372036854775809"] {
            let source = format!(
                "package app\ntype T : integer\ntype H : integer [0..]\n\
                 const A : integer = {value}\nconst B : T = {value}\n"
            );
            let checked = check_source("app", &source);
            assert_eq!(
                spanned_codes(&checked, &source),
                vec![("TYPL-108", value), ("TYPL-108", value)],
                "{:?}",
                checked.diagnostics
            );
        }
        let source =
            "package app\nconst A : integer = 9223372036854775808\nconst B : integer = A\n";
        let checked = check_source("app", source);
        assert_eq!(
            spanned_codes(&checked, source),
            vec![("TYPL-108", "9223372036854775808"), ("TYPL-108", "A")]
        );
        // A range that the value also violates draws one report.
        let source = "package app\ntype T : integer [0..9]\nconst A : T = 9223372036854775808\n";
        let checked = check_source("app", source);
        assert_eq!(
            spanned_codes(&checked, source),
            vec![("TYPL-108", "9223372036854775808")]
        );
        // The edges, a float constant and an untyped constant are accepted:
        // the last two can be bounds of a float range.
        let checked = check_source(
            "app",
            "package app\nconst A : integer = 9223372036854775807\n\
             const B : integer = -9223372036854775808\n\
             const C : float = 9223372036854775808\nconst D = 9223372036854775808\n",
        );
        assert!(
            checked
                .diagnostics
                .iter()
                .all(|d| d.severity != Severity::Error)
        );
    }

    /// An init value of an integer type with an open range is still an
    /// `int64`: TYPL-109 for a type or field, RIDL-110 for a signal override.
    #[test]
    fn an_integer_init_outside_int64_is_refused() {
        let big = "9223372036854775808";
        let source = format!(
            "package app\ntype T : integer = {big}\n\
             struct S {{ a : integer = {big}, b : integer [0..] = {big} }}\n"
        );
        let checked = check_source("app", &source);
        assert_eq!(
            spanned_codes(&checked, &source),
            vec![("TYPL-109", big); 3],
            "{:?}",
            checked.diagnostics
        );
        let source =
            format!("package app\ntype T : integer\ninterface I {{\n  signal s : T = {big}\n}}\n");
        let checked = check_ridl("app", &source);
        assert_eq!(
            spanned_codes(&checked, &source),
            vec![("RIDL-110", big)],
            "{:?}",
            checked.diagnostics
        );
    }

    /// A `reserved` value outside `int64` was dropped from the IR without a
    /// diagnostic.
    #[test]
    fn a_reserved_value_outside_int64_is_typl_111() {
        let big = "9223372036854775808";
        let source = format!(
            "package app\nstruct S {{ a : boolean, reserved {big} }}\n\
             enum E {{ A = 0, reserved {big} }}\nunion U {{ a : S, reserved {big} }}\n"
        );
        let checked = check_source("app", &source);
        assert_eq!(
            spanned_codes(&checked, &source),
            vec![("TYPL-111", big); 3],
            "{:?}",
            checked.diagnostics
        );
        let source = format!("package app\ninterface I {{\n  reserved {big}\n}}\n");
        let checked = check_ridl("app", &source);
        assert_eq!(
            spanned_codes(&checked, &source),
            vec![("TYPL-111", big)],
            "{:?}",
            checked.diagnostics
        );
        // A value outside `int32` but inside `int64` stays legal (typl §8).
        let checked = check_source(
            "app",
            "package app\nenum E { A = 0, reserved 2147483648 }\n",
        );
        assert!(
            checked
                .diagnostics
                .iter()
                .all(|d| d.severity != Severity::Error)
        );
    }

    /// A length or count bound past `u64`, the width the IR holds it in, was
    /// replaced by the default bound or by zero.
    #[test]
    fn a_length_bound_past_u64_is_typl_111() {
        let big = "18446744073709551616";
        for declaration in [
            format!("type A : string [0..{big}]"),
            format!("type A : string [{big}]"),
            format!("type A : bytes [{big}..{big}]"),
            format!("struct S {{ a : [boolean; {big}] }}"),
            format!("struct S {{ a : [boolean; 0..{big}] }}"),
            format!("struct S {{ a : [boolean: boolean; 0..{big}] }}"),
        ] {
            let source = format!("package app\n{declaration}\n");
            let checked = check_source("app", &source);
            let found = spanned_codes(&checked, &source);
            assert!(
                !found.is_empty() && found.iter().all(|d| *d == ("TYPL-111", big)),
                "{declaration}: {:?}",
                checked.diagnostics
            );
        }
        // `u64::MAX` is how a source spells a sequence with no practical
        // upper limit.
        let checked = check_source(
            "app",
            "package app\ntype A : string [0..18446744073709551615]\n\
             struct S { a : [boolean; 0..18446744073709551615] }\n",
        );
        assert!(
            checked
                .diagnostics
                .iter()
                .all(|d| d.severity != Severity::Error)
        );
    }

    /// `codes` without TYPL-115, the report that a minimum above 0 leaves no
    /// derivable init value.
    fn length_codes(checked: &CheckedPackage) -> Vec<&str> {
        let mut found = codes(checked);
        found.retain(|code| *code != "TYPL-115");
        found
    }

    /// The `(len_min, len_max)` pairs of the alias `A`, of the struct field
    /// `S.a` typed by it, and of the inline field `S.b`.
    fn open_length_limits(primitive: &str, bound: &str) -> Vec<(Option<u64>, Option<u64>)> {
        let checked = check_source(
            "app",
            &format!(
                "package app\ntype A : {primitive} {bound}\n\
                 struct S {{ a : A, b : {primitive} {bound} }}\n"
            ),
        );
        assert!(
            length_codes(&checked).is_empty(),
            "{primitive} {bound}: {:?}",
            checked.diagnostics
        );
        let v2::struct_member::Member::Field(field) = struct_def(&checked, "S").members[1]
            .member
            .as_ref()
            .unwrap()
        else {
            panic!("expected a field");
        };
        let Some(v2::field_type::Kind::InlineScalar(inline)) = &field.r#type.as_ref().unwrap().kind
        else {
            panic!("expected an inline scalar");
        };
        [&type_def(&checked, "A").constraint, &inline.constraint]
            .into_iter()
            .map(|constraint| {
                let constraint = constraint.as_ref().unwrap();
                (constraint.len_min, constraint.len_max)
            })
            .collect()
    }

    /// `[n..]` sets the minimum and keeps the default maximum, `[..n]` sets
    /// the maximum with a minimum of 0 (§5.3, §5.4). A single length above the
    /// default maximum stays a fixed length.
    #[test]
    fn an_open_ended_length_sets_the_written_bound() {
        for primitive in ["string", "bytes"] {
            for (bound, limits) in [
                ("[3..]", (3, 256)),
                ("[256..]", (256, 256)),
                ("[..3]", (0, 3)),
                ("[..300]", (0, 300)),
                ("[300]", (300, 300)),
            ] {
                assert_eq!(
                    open_length_limits(primitive, bound),
                    vec![(Some(limits.0), Some(limits.1)); 2],
                    "{primitive} {bound}"
                );
            }
        }
    }

    /// A limit that is negative, not an integer or past `u64` is TYPL-111 in
    /// every written form, and no missing-bounds warning goes with it.
    #[test]
    fn a_length_limit_outside_the_domain_is_refused() {
        let big = "18446744073709551616";
        for primitive in ["string", "bytes"] {
            for (bound, at) in [
                ("[..-1]", "-1"),
                ("[-1..]", "-1"),
                ("[5..2.5]", "2.5"),
                ("[2.5..1]", "2.5"),
                ("[..2.5]", "2.5"),
                ("[2.5]", "2.5"),
                ("[1..2.5]", "2.5"),
                ("[true]", "true"),
                ("[true..]", "true"),
                (&format!("[{big}..]"), big),
                (&format!("[..{big}]"), big),
            ] {
                let source = format!("package app\ntype A : {primitive} {bound}\n");
                let checked = check_source("app", &source);
                assert_eq!(
                    spanned_codes(&checked, &source),
                    vec![("TYPL-111", at)],
                    "{primitive} {bound}: {:?}",
                    checked.diagnostics
                );
                assert_eq!(
                    length_codes(&checked),
                    vec!["TYPL-111"],
                    "{primitive} {bound}"
                );
            }
        }
    }

    /// A limit written with a decimal point is accepted when its value is a
    /// whole number (§5.3).
    #[test]
    fn a_whole_length_limit_written_with_a_decimal_point_is_accepted() {
        for primitive in ["string", "bytes"] {
            for (bound, limits) in [
                ("[3.0]", (3, 3)),
                ("[3.0..]", (3, 256)),
                ("[..3.0]", (0, 3)),
                ("[1.0..3.0]", (1, 3)),
            ] {
                assert_eq!(
                    open_length_limits(primitive, bound),
                    vec![(Some(limits.0), Some(limits.1)); 2],
                    "{primitive} {bound}"
                );
            }
            let checked = check_source(
                "app",
                &format!("package app\nconst N = 3.0\ntype A : {primitive} [N]\n"),
            );
            assert!(
                length_codes(&checked).is_empty(),
                "{:?}",
                checked.diagnostics
            );
            let constraint = type_def(&checked, "A").constraint.as_ref().unwrap();
            assert_eq!((constraint.len_min, constraint.len_max), (Some(3), Some(3)));
        }
    }

    /// `step` quantizes floats only (§4.3), so on a length it is TYPL-105. The
    /// limits written before it are still checked, and the report on them does
    /// not cover the `step` clause.
    #[test]
    fn a_step_on_a_length_is_refused() {
        for primitive in ["string", "bytes"] {
            for (bound, at) in [
                ("[0..5 step 1]", "1"),
                ("[3.. step 2]", "2"),
                ("[..3 step 4]", "4"),
                ("[0..5 step \"x\"]", "\"x\""),
            ] {
                let source = format!("package app\ntype A : {primitive} {bound}\n");
                let checked = check_source("app", &source);
                assert_eq!(
                    spanned_codes(&checked, &source),
                    vec![("TYPL-105", at)],
                    "{primitive} {bound}: {:?}",
                    checked.diagnostics
                );
            }
            let source = format!("package app\ntype A : {primitive} [5..3 step 1]\n");
            let checked = check_source("app", &source);
            let mut found = spanned_codes(&checked, &source);
            found.sort_unstable();
            assert_eq!(
                found,
                vec![("TYPL-104", "5..3"), ("TYPL-105", "1")],
                "{:?}",
                checked.diagnostics
            );
        }
        let checked = check_source("app", "package app\ntype A : float [0.0..5.0 step 0.5]\n");
        assert!(codes(&checked).is_empty(), "{:?}", checked.diagnostics);
    }

    /// An invalid written maximum is not replaced by the default maximum.
    #[test]
    fn an_invalid_maximum_is_not_compared_as_the_default_one() {
        let source = "package app\ntype A : string [300..-1]\n";
        let checked = check_source("app", source);
        assert_eq!(
            spanned_codes(&checked, source),
            vec![("TYPL-111", "-1")],
            "{:?}",
            checked.diagnostics
        );
    }

    /// A constraint with no length limit keeps the default and its report.
    #[test]
    fn a_match_clause_alone_is_not_a_written_length() {
        let checked = check_source("app", "package app\ntype A : string [matches /a*/]\n");
        assert_eq!(
            length_codes(&checked),
            vec!["TYPL-103"],
            "{:?}",
            checked.diagnostics
        );
    }

    #[test]
    fn a_collection_count_must_name_a_number() {
        for (limit, code) in [
            ("NOPE", Some("")),
            ("Level", Some("")),
            ("B", Some("TYPL-105")),
            ("TEXT", Some("TYPL-105")),
            ("R", Some("TYPL-105")),
            ("GEAR", None),
            ("OPEN_GEAR", None),
            ("DOORS", None),
            ("-GEAR", Some("TYPL-105")),
            ("true", Some("TYPL-111")),
            ("false", Some("TYPL-111")),
            ("\"x\"", Some("TYPL-111")),
            ("-M", Some("TYPL-111")),
        ] {
            for count in [
                limit.to_owned(),
                format!("{limit}..6"),
                format!("1..{limit}"),
            ] {
                for element in ["boolean", "integer : boolean"] {
                    let source = format!(
                        "package app\ntype Level : integer [0..3]\nconst M = 5\nconst B = true\n\
                         const TEXT = \"s\"\nconst R = /a/\n\
                         enum Gear {{ HIGH = 5 }}\nconst GEAR : Gear = 5\n\
                         open enum Mode {{ LOW = 1 }}\nconst OPEN_GEAR : Mode = 5\n\
                         enumset Doors {{ LEFT = 0, RIGHT = 1 }}\nconst DOORS : Doors = 3\n\
                         struct S {{ a : [{element}; {count}] }}\n"
                    );
                    let checked = check_source("app", &source);
                    assert_eq!(
                        spanned_codes(&checked, &source),
                        code.map(|code| (code, limit)).as_slice(),
                        "{source}"
                    );
                }
            }
        }
    }

    #[test]
    fn an_unclosed_collection_does_not_read_the_next_field_as_a_count() {
        for element in ["boolean", "integer : boolean"] {
            let source = format!("package app\nstruct S {{ a : [{element};\n b : {{\n");
            let checked = check_source("app", &source);
            assert!(
                spanned_codes(&checked, &source).is_empty(),
                "{:?}",
                checked.diagnostics
            );
        }
    }

    /// A count of an array or a map that has a fractional part is TYPL-111, on
    /// the limit, however the limit is written. No missing-bounds report
    /// follows it.
    #[test]
    fn a_fractional_collection_count_is_refused() {
        for (count, at) in [
            ("2.5", "2.5"),
            ("2.5..4", "2.5"),
            ("1..2.5", "2.5"),
            ("3..2.5", "2.5"),
            ("H", "H"),
            ("0..CHAIN", "CHAIN"),
            ("TYPED", "TYPED"),
        ] {
            for field in [
                format!("[boolean; {count}]"),
                format!("[integer : boolean; {count}]"),
            ] {
                let source = format!(
                    "package app\nconst H = 2.5\nconst CHAIN = H\n\
                     type R : float [0.0..10.0 step 0.5]\nconst TYPED : R = 2.5\n\
                     struct S {{ a : {field} }}\n"
                );
                let checked = check_source("app", &source);
                assert_eq!(
                    spanned_codes(&checked, &source),
                    vec![("TYPL-111", at)],
                    "{field}: {:?}",
                    checked.diagnostics
                );
            }
        }
    }

    /// A whole count written with a decimal point keeps its value.
    #[test]
    fn a_whole_collection_count_written_with_a_decimal_point_is_accepted() {
        let checked = check_source(
            "app",
            "package app\nconst N = 3.0\nstruct S { a : [boolean; 2.0], b : [boolean; 1.0..N] }\n",
        );
        assert!(
            checked
                .diagnostics
                .iter()
                .all(|d| d.severity != Severity::Error),
            "{:?}",
            checked.diagnostics
        );
    }

    /// A limit that names no numeric constant is refused as a range bound is.
    #[test]
    fn a_length_limit_that_names_no_number_is_refused() {
        for bound in ["[NOPE]", "[NOPE..]", "[..NOPE]", "[0..NOPE]"] {
            let source = format!("package app\ntype A : string {bound}\n");
            let checked = check_source("app", &source);
            assert_eq!(
                spanned_codes(&checked, &source),
                vec![("", "NOPE")],
                "{bound}: {:?}",
                checked.diagnostics
            );
            assert_eq!(
                checked.diagnostics[0].message,
                "unknown constant `NOPE` in length bound"
            );
            let source = format!(
                "package app\nconst C = \"x\"\ntype A : string {}\n",
                bound.replace("NOPE", "C")
            );
            let checked = check_source("app", &source);
            assert_eq!(
                spanned_codes(&checked, &source),
                vec![("TYPL-105", "C")],
                "{bound}: {:?}",
                checked.diagnostics
            );
            assert_eq!(
                checked.diagnostics[0].message,
                "length bound constant `C` is not numeric"
            );
        }
        let checked = check_source(
            "app",
            "package app\nconst LOW = 2\ntype A : string [LOW..]\n",
        );
        assert!(
            length_codes(&checked).is_empty(),
            "{:?}",
            checked.diagnostics
        );
        let constraint = type_def(&checked, "A").constraint.as_ref().unwrap();
        assert_eq!(
            (constraint.len_min, constraint.len_max),
            (Some(2), Some(256))
        );
    }

    /// The default maximum of `[n..]` takes part in the minimum-and-maximum
    /// check.
    #[test]
    fn an_open_ended_minimum_above_the_default_maximum_is_typl_104() {
        for primitive in ["string", "bytes"] {
            let source = format!("package app\ntype A : {primitive} [257..]\n");
            let checked = check_source("app", &source);
            assert_eq!(
                length_codes(&checked),
                vec!["TYPL-104"],
                "{:?}",
                checked.diagnostics
            );
            assert_eq!(
                spanned_codes(&checked, &source),
                vec![("TYPL-104", "257..")]
            );
        }
    }

    /// An open-ended length takes part in init validation and init derivation.
    #[test]
    fn an_open_ended_length_limits_an_init_value() {
        for (bound, init) in [("[3..]", "ab"), ("[..3]", "abcd")] {
            let source = format!(
                "package app\ntype A : string {bound}\n\
                 struct S {{ a : A = \"{init}\", b : string {bound} = \"{init}\" }}\n"
            );
            let checked = check_source("app", &source);
            assert_eq!(
                length_codes(&checked),
                vec!["TYPL-109", "TYPL-109"],
                "{bound}: {:?}",
                checked.diagnostics
            );
        }
        // No init value is derivable for an inline field when the empty
        // string is too short.
        let checked = check_ridl(
            "app",
            "package app\nstruct S { a : string [3..] }\ninterface I {\n  signal s : S @10ms\n}\n",
        );
        assert_eq!(
            codes(&checked),
            vec!["RIDL-109"],
            "{:?}",
            checked.diagnostics
        );
    }

    /// A fixed-count array becomes a fixed-size array of the generated code,
    /// which cannot hold more than `int64` elements.
    #[test]
    fn a_fixed_array_count_outside_int64_is_typl_111() {
        for count in ["9223372036854775808", "18446744073709551615"] {
            for bound in [count.to_string(), format!("{count}..{count}")] {
                let source = format!("package app\nstruct S {{ a : [boolean; {bound}] }}\n");
                let checked = check_source("app", &source);
                assert_eq!(
                    spanned_codes(&checked, &source),
                    vec![("TYPL-111", bound.as_str())],
                    "{:?}",
                    checked.diagnostics
                );
            }
        }
        let checked = check_source(
            "app",
            "package app\nstruct S { a : [boolean; 9223372036854775807], \
             m : [boolean: boolean; 9223372036854775808] }\n",
        );
        assert!(
            checked
                .diagnostics
                .iter()
                .all(|d| d.severity != Severity::Error)
        );
    }

    /// A length or count bound whose minimum exceeds its maximum admits no
    /// value: TYPL-104, as for a numeric range (typl §4.2).
    #[test]
    fn an_inverted_length_bound_is_typl_104() {
        for (declaration, bound) in [
            ("type A : string [5..2]", "5..2"),
            ("type B : bytes [9..1]", "9..1"),
            ("struct S { c : [boolean; 3..2] }", "3..2"),
            ("struct S { m : [boolean: boolean; 7..1] }", "7..1"),
            ("const N : integer = 9\ntype A : string [N..1]", "N..1"),
        ] {
            let source = format!("package app\n{declaration}\n");
            let checked = check_source("app", &source);
            assert_eq!(
                spanned_codes(&checked, &source),
                vec![("TYPL-104", bound)],
                "{declaration}: {:?}",
                checked.diagnostics
            );
        }
        let checked = check_source(
            "app",
            "package app\ntype A : string [2..2]\ntype B : bytes [..4]\n\
             type C : string [1..]\nstruct S { c : [boolean; 0..0] }\n",
        );
        assert!(
            checked
                .diagnostics
                .iter()
                .all(|d| d.severity != Severity::Error)
        );
    }

    /// A negative limit is outside the domain of a length: TYPL-111.
    #[test]
    fn a_negative_length_bound_is_typl_111() {
        for (declaration, limit) in [
            ("type N : string [-1..2]", "-1"),
            ("type N : bytes [-3]", "-3"),
            ("struct S { c : [boolean; -3..2] }", "-3"),
            ("struct S { c : [boolean; 0..-2] }", "-2"),
            ("struct S { c : [boolean: boolean; -1] }", "-1"),
            ("const L : integer = -1\ntype N : string [0..L]", "L"),
        ] {
            let source = format!("package app\n{declaration}\n");
            let checked = check_source("app", &source);
            assert_eq!(
                spanned_codes(&checked, &source),
                vec![("TYPL-111", limit)],
                "{declaration}: {:?}",
                checked.diagnostics
            );
        }
    }

    /// A strict enum without a value and a union without an arm have no
    /// inhabitant: TYPL-227 on the declaration name. `reserved` entries are
    /// neither.
    #[test]
    fn an_empty_enum_or_union_is_typl_227() {
        for declaration in [
            "enum E {}",
            "error enum E {}",
            "enum E { reserved 1 }",
            "union E {}",
            "error union E {}",
            "union E { reserved a }",
        ] {
            let source = format!("package app\n{declaration}\n");
            let checked = check_source("app", &source);
            assert_eq!(
                spanned_codes(&checked, &source),
                vec![("TYPL-227", "E")],
                "{declaration}: {:?}",
                checked.diagnostics
            );
        }
    }

    /// The reference allows an open enum without a value (TYPL-413 warns), an
    /// enum set without a bit and a struct without a field. An enum whose one
    /// value is refused is not reported as empty too.
    #[test]
    fn other_empty_declarations_are_not_typl_227() {
        let checked = check_source(
            "app",
            "package app\nopen enum O {}\nenumset W {}\nopen enumset X {}\nstruct S {}\n",
        );
        assert!(
            checked
                .diagnostics
                .iter()
                .all(|d| d.severity != Severity::Error)
        );
        let checked = check_source("app", "package app\nenum E { A = x }\n");
        assert_eq!(codes(&checked), ["TYPL-203"]);
    }

    /// A constant that already draws the nominal-type TYPL-108 (§5.7) draws
    /// no second one for its value.
    #[test]
    fn a_nominal_violation_outside_int64_draws_one_typl_108() {
        let source = "package app\ntype T : integer\ntype U : integer\n\
                      const A : U = 9223372036854775808\nconst B : T = A\n";
        let checked = check_source("app", source);
        assert_eq!(
            spanned_codes(&checked, source),
            vec![("TYPL-108", "9223372036854775808"), ("TYPL-108", "A")],
            "{:?}",
            checked.diagnostics
        );
    }

    /// A negative length is refused also when it is not an integer.
    #[test]
    fn a_negative_non_integer_length_is_typl_111() {
        for declaration in ["type A : string [-2.5]", "struct S { a : [boolean; -2.5] }"] {
            let source = format!("package app\n{declaration}\n");
            let checked = check_source("app", &source);
            assert_eq!(
                spanned_codes(&checked, &source),
                vec![("TYPL-111", "-2.5")],
                "{declaration}: {:?}",
                checked.diagnostics
            );
        }
    }

    /// The `int64` limit of a fixed array count does not apply to the limits
    /// of a variable array.
    #[test]
    fn a_variable_array_count_may_exceed_int64() {
        let checked = check_source(
            "app",
            "package app\nstruct S { a : [boolean; 9223372036854775808..18446744073709551615] }\n",
        );
        assert!(
            checked
                .diagnostics
                .iter()
                .all(|d| d.severity != Severity::Error)
        );
    }

    /// A declaration that did not parse is not also reported as empty.
    #[test]
    fn a_declaration_that_does_not_parse_draws_no_typl_227() {
        for declaration in [
            "enum E {",
            "enum E",
            "union E",
            "union E | a | b",
            "enum E { ! }",
            "union E { ! }",
        ] {
            let source = format!("package app\n{declaration}\n");
            let checked = check_source("app", &source);
            assert!(
                !codes_all(&checked).contains(&"TYPL-227"),
                "{declaration}: {:?}",
                checked.diagnostics
            );
        }
    }

    /// An integer too large for `int64`, in either direction, was dropped by
    /// the same skip. It is an integer, so it draws TYPL-111, the code for a
    /// bit position outside the `int64` domain, and not TYPL-219. The report
    /// is placed on the position and names the bit, and the bit is left out
    /// of the IR rather than lowered to a saturated position.
    #[test]
    fn an_enumset_bit_position_past_int64_is_typl_111() {
        for position in ["9223372036854775808", "-9223372036854775809"] {
            let source = format!("package app\nenumset W {{ A = {position}, B = 1 }}\n");
            let checked = check_source("app", &source);
            assert_eq!(
                codes(&checked),
                vec!["TYPL-111"],
                "{position}: got: {:?}",
                checked.diagnostics
            );
            let diagnostic = &checked.diagnostics[0];
            let start = source
                .find(position)
                .expect("the position is in the source");
            assert_eq!(usize::from(diagnostic.primary.range.start()), start);
            assert_eq!(
                usize::from(diagnostic.primary.range.end()),
                start + position.len()
            );
            assert!(
                diagnostic.message.contains("`A`") && diagnostic.message.contains(position),
                "{}",
                diagnostic.message
            );
            let Some(v2::decl::Kind::EnumSetDef(def)) = &decl(&checked, "W").kind else {
                panic!("W is an enumset def");
            };
            let bits: Vec<(&str, i64)> = def
                .bits
                .iter()
                .map(|bit| (bit.name.as_str(), bit.value))
                .collect();
            assert_eq!(bits, vec![("B", 1)], "{position}");
        }
    }

    /// The message quotes the position's significant text, so a sign written
    /// apart from its digits is quoted as `-1.5`, not as the source spacing.
    #[test]
    fn typl_219_quotes_the_position_without_its_inner_spacing() {
        let checked = check_source("app", "package app\nenumset W { A = - 1.5 }\n");
        assert_eq!(codes(&checked), vec!["TYPL-219"]);
        let message = &checked.diagnostics[0].message;
        assert!(message.contains("`-1.5`"), "{message}");
    }

    #[test]
    fn enum_int32_domain() {
        for prefix in ["", "open "] {
            for value in ["2147483647", "-2147483648", "2147483648", "-2147483649"] {
                let checked = check_source(
                    "app",
                    &format!("package app\n{prefix}enum E {{ A = {value} }}\n"),
                );
                let expected = if ["2147483648", "-2147483649"].contains(&value) {
                    vec!["TYPL-225"]
                } else {
                    vec![]
                };
                assert_eq!(codes(&checked), expected, "{prefix}{value}");
                if !expected.is_empty() {
                    let message = &checked.diagnostics[0].message;
                    for text in ["A", value, "-2147483648..=2147483647"] {
                        assert!(message.contains(text), "{message}");
                    }
                }
            }
        }
    }

    #[test]
    fn reserved_enum_values_are_exempt_from_int32_domain() {
        for value in ["2147483648", "-2147483649"] {
            let checked = check_source(
                "app",
                &format!("package app\nenum E {{ reserved {value}, A = 0 }}\n"),
            );
            assert!(codes(&checked).is_empty(), "{value}: {:?}", codes(&checked));
            let Some(v2::decl::Kind::EnumDef(def)) = &decl(&checked, "E").kind else {
                panic!("enum");
            };
            assert_eq!(def.reserved.len(), 1);
            assert_eq!(def.reserved[0].value, Some(value.parse::<i64>().unwrap()));
        }
    }

    #[test]
    fn enum_int32_check_preserves_other_checks() {
        let checked = check_source(
            "app",
            "package app\nenum E { reserved 2147483648, A = 2147483648, B = 2147483648 }\n",
        );
        let found = codes(&checked);
        assert_eq!(found.iter().filter(|c| **c == "TYPL-225").count(), 2);
        assert!(found.contains(&"TYPL-203"));
        assert!(found.contains(&"TYPL-210"));
    }

    #[test]
    fn enum_int32_domain_does_not_limit_enumsets() {
        let checked = check_source("app", "package app\nenumset W { HIGH = 63 }\n");
        assert!(codes(&checked).is_empty());
        let Some(v2::decl::Kind::EnumSetDef(def)) = &decl(&checked, "W").kind else {
            panic!("enumset");
        };
        assert_eq!(def.bits[0].value, 63);
        assert_eq!(def.width, v2::IntWidth::U64 as i32);
    }

    /// The issue asked whether the enum path has the same gap. It does not:
    /// an enum value that is not a number with an integer value draws
    /// TYPL-203 and is not lowered. Pinned here so the two paths stay in
    /// step.
    #[test]
    fn typl_203_refuses_an_enum_value_that_is_not_an_integer() {
        for value in [
            "\"x\"",
            "1.5",
            "true",
            "/x/",
            "LIMIT",
            "9223372036854775808",
            "-9223372036854775809",
        ] {
            let source = format!(
                "package app\nconst LIMIT : integer = 1\nenum E {{ A = {value}, B = 1 }}\n"
            );
            let checked = check_source("app", &source);
            assert_eq!(
                codes(&checked),
                vec!["TYPL-203"],
                "{value}: got: {:?}",
                checked.diagnostics
            );
            let Some(v2::decl::Kind::EnumDef(def)) = &decl(&checked, "E").kind else {
                panic!("E is an enum def");
            };
            let values: Vec<&str> = def.values.iter().map(|v| v.name.as_str()).collect();
            assert_eq!(values, vec!["B"], "{value}");
        }
    }

    /// A refused bit is still left out of the IR: it has no position to
    /// lower, and the valid bits beside it still lower.
    #[test]
    fn typl_219_leaves_the_valid_bits_in_the_ir() {
        let checked = check_source("app", "package app\nenumset W { A = \"x\", B = 1 }\n");
        assert_eq!(codes(&checked), vec!["TYPL-219"]);
        let Some(v2::decl::Kind::EnumSetDef(def)) = &decl(&checked, "W").kind else {
            panic!("W is an enumset def");
        };
        let bits: Vec<(&str, i64)> = def
            .bits
            .iter()
            .map(|bit| (bit.name.as_str(), bit.value))
            .collect();
        assert_eq!(bits, vec![("B", 1)]);
    }

    #[test]
    fn derived_enumset_copies_bits_and_width() {
        let checked = check_source(
            "app",
            "package app\nenum Warning { LOW_FUEL = 0, CHECK_ENGINE = 1 }\nenumset WarningFlags : Warning\n",
        );
        assert!(codes(&checked).is_empty(), "got: {:?}", checked.diagnostics);
        let Some(v2::decl::Kind::EnumSetDef(def)) = &decl(&checked, "WarningFlags").kind else {
            panic!("WarningFlags is an enumset def");
        };
        assert_eq!(def.backing_enum.as_deref(), Some("Warning"));
        assert_eq!(
            def.bits.iter().map(|b| b.value).collect::<Vec<_>>(),
            vec![0, 1],
            "the derived form copies the backing enum's values",
        );
        assert_eq!(def.width, v2::IntWidth::U8 as i32);
    }

    // --- TYPL-208/209: string/bytes fields and map keys -------------------

    #[test]
    fn typl_208_bare_string_field() {
        let checked = check_source("app", "package app\nstruct S { s : string }\n");
        assert_eq!(codes(&checked), vec!["TYPL-208"]);
    }

    /// `bytes [8]` is an inline constrained scalar (Appendix B's
    /// `RawWheelFrame`), not a direct primitive use — no TYPL-208.
    #[test]
    fn constrained_bytes_field_is_an_inline_scalar() {
        let checked = check_source("app", "package app\nstruct S { frame : bytes [8] }\n");
        assert!(codes(&checked).is_empty(), "got: {:?}", checked.diagnostics);
        let v2::struct_member::Member::Field(field) = struct_def(&checked, "S").members[0]
            .member
            .as_ref()
            .unwrap()
        else {
            panic!("expected a field");
        };
        let Some(v2::field_type::Kind::InlineScalar(inline)) = &field.r#type.as_ref().unwrap().kind
        else {
            panic!("expected an inline scalar");
        };
        let constraint = inline.constraint.as_ref().unwrap();
        assert_eq!(constraint.len_min, Some(8));
        assert_eq!(constraint.len_max, Some(8));
    }

    /// §12.2 admits a bare `string` key where §15.3 keeps one out of a field
    /// position. §4.4–§4.5's `[0..256]` default applies there too, so the key
    /// lowers to an inline scalar carrying the bound, with TYPL-103 (#457).
    #[test]
    fn bare_string_map_key_takes_the_default_length_bound() {
        let checked = check_source(
            "app",
            "package app\ntype Speed: km/h [0.0..250.0 step 0.5]\nstruct S { m : [string : Speed; 0..4] }\n",
        );
        assert_eq!(codes(&checked), vec!["TYPL-103"]);
        let v2::struct_member::Member::Field(field) = struct_def(&checked, "S").members[0]
            .member
            .as_ref()
            .unwrap()
        else {
            panic!("expected a field");
        };
        let Some(v2::field_type::Kind::Map(map)) = &field.r#type.as_ref().unwrap().kind else {
            panic!("expected a map");
        };
        let Some(v2::field_type::Kind::InlineScalar(key)) = &map.key.as_ref().unwrap().kind else {
            panic!("expected an inline scalar key");
        };
        let constraint = key.constraint.as_ref().unwrap();
        assert_eq!(constraint.len_min, Some(0));
        assert_eq!(constraint.len_max, Some(256));
    }

    /// A bare `bytes` key takes the same default.
    #[test]
    fn bare_bytes_map_key_takes_the_default_length_bound() {
        let checked = check_source(
            "app",
            "package app\ntype Speed: km/h [0.0..250.0 step 0.5]\nstruct S { m : [bytes : Speed; 0..4] }\n",
        );
        assert_eq!(codes(&checked), vec!["TYPL-103"]);
    }

    /// A key that writes its own length bound keeps it, and draws no warning.
    #[test]
    fn constrained_string_map_key_keeps_its_own_bound() {
        let checked = check_source(
            "app",
            "package app\ntype Speed: km/h [0.0..250.0 step 0.5]\nstruct S { m : [string [0..8] : Speed; 0..4] }\n",
        );
        assert!(codes(&checked).is_empty(), "got: {:?}", checked.diagnostics);
        let v2::struct_member::Member::Field(field) = struct_def(&checked, "S").members[0]
            .member
            .as_ref()
            .unwrap()
        else {
            panic!("expected a field");
        };
        let Some(v2::field_type::Kind::Map(map)) = &field.r#type.as_ref().unwrap().kind else {
            panic!("expected a map");
        };
        let Some(v2::field_type::Kind::InlineScalar(key)) = &map.key.as_ref().unwrap().kind else {
            panic!("expected an inline scalar key");
        };
        let constraint = key.constraint.as_ref().unwrap();
        assert_eq!(constraint.len_min, Some(0));
        assert_eq!(constraint.len_max, Some(8));
    }

    #[test]
    fn typl_209_map_key_not_a_named_string_type() {
        let checked = check_source(
            "app",
            "package app\ntype Speed: km/h [0.0..250.0 step 0.5]\nstruct S { m : [Speed : Name; 0..4] }\n",
        );
        assert_eq!(codes(&checked), vec!["TYPL-209"]);
    }

    // --- TYPL-210/211: reserved tombstones (§7.4) -------------------------

    /// The §7.4 tombstone example, verbatim: ordinals count reserved slots,
    /// 1-based.
    #[test]
    fn tombstone_example_assigns_ordinals_around_the_slot() {
        let checked = check_source(
            "app",
            "package app\n\
             type Speed: km/h [0.0..250.0 step 0.5]\n\
             struct DriverProfile {\n\
               name     : Name\n\
               reserved legacyChecksum      // was ordinal 2 — slot retired, never reused\n\
               speed    : Speed\n\
             }\n",
        );
        assert!(codes(&checked).is_empty(), "got: {:?}", checked.diagnostics);
        let members = &struct_def(&checked, "DriverProfile").members;
        assert_eq!(members.len(), 3);
        let v2::struct_member::Member::Field(name_field) = members[0].member.as_ref().unwrap()
        else {
            panic!("member 1 is a field");
        };
        assert_eq!((name_field.name.as_str(), name_field.ordinal), ("name", 1));
        let v2::struct_member::Member::Reserved(tombstone) = members[1].member.as_ref().unwrap()
        else {
            panic!("member 2 is reserved");
        };
        assert_eq!(tombstone.ordinal, 2);
        assert_eq!(tombstone.name.as_deref(), Some("legacyChecksum"));
        let v2::struct_member::Member::Field(speed_field) = members[2].member.as_ref().unwrap()
        else {
            panic!("member 3 is a field");
        };
        assert_eq!(
            (speed_field.name.as_str(), speed_field.ordinal),
            ("speed", 3)
        );
    }

    #[test]
    fn typl_210_field_redeclared_under_reserved() {
        let checked = check_source(
            "app",
            "package app\nstruct S { reserved legacyChecksum\n legacyChecksum : Name }\n",
        );
        assert_eq!(codes(&checked), vec!["TYPL-210"]);
    }

    /// `reserved` in enum bodies retires the integer value (§7.4): reusing it
    /// is TYPL-210.
    #[test]
    fn typl_210_enum_value_redeclared_under_reserved() {
        let checked = check_source("app", "package app\nenum E { A = 0, reserved 3, B = 3 }\n");
        assert_eq!(codes(&checked), vec!["TYPL-210"]);
    }

    #[test]
    fn typl_211_duplicate_reserved_entry() {
        let checked = check_source(
            "app",
            "package app\nstruct S { reserved legacy\n reserved legacy\n x : Name }\n",
        );
        assert_eq!(codes(&checked), vec!["TYPL-211"]);
        assert_eq!(checked.diagnostics[0].severity, Severity::Warning);
    }

    // --- RIDL-149 over union arms (ADR-0016 amendment, decision D) --------

    /// The three arm sources of decision D's table share a prelude: two
    /// named types for the arms to reference, since typl §10 admits named
    /// types only.
    fn union_source(first: &str, second: &str) -> String {
        format!(
            "package app\n\
             struct A {{ v : Counter }}\n\
             struct B {{ v : Counter }}\n\
             type Counter : integer [0..255]\n\
             union U {{ {first} : A, {second} : B }}\n"
        )
    }

    /// The same prelude with a third named type, for the reports that name
    /// two different earlier arms.
    fn union_source_3(first: &str, second: &str, third: &str) -> String {
        format!(
            "package app\n\
             struct A {{ v : Counter }}\n\
             struct B {{ v : Counter }}\n\
             struct C {{ v : Counter }}\n\
             type Counter : integer [0..255]\n\
             union U {{ {first} : A, {second} : B, {third} : C }}\n"
        )
    }

    /// Row 1 of decision D's table: the pair collides under both transforms.
    /// This is the shipped defect — the Rust backend emitted the variant
    /// `FooBar` twice, which `rustc` rejects with E0428.
    #[test]
    fn ridl_149_union_arms_colliding_under_both_transforms_are_refused() {
        let checked = check_source("app", &union_source("foo_bar", "fooBar"));
        assert_eq!(
            codes(&checked),
            vec!["RIDL-149"],
            "got: {:?}",
            checked.diagnostics
        );
    }

    /// Row 2: the pair collides under `camel_case` only. A check keyed on
    /// `snake_case` alone lets this through, and it is the Rust defect —
    /// `snake_case` gives `xy` and `x_y`, which both wire backends accept.
    #[test]
    fn ridl_149_union_arms_colliding_under_camel_case_only_are_refused() {
        let checked = check_source("app", &union_source("XY", "x_y"));
        assert_eq!(
            codes(&checked),
            vec!["RIDL-149"],
            "got: {:?}",
            checked.diagnostics
        );
    }

    /// Row 3: the pair collides under `snake_case` only. A check keyed on
    /// `camel_case` alone lets this through, and it is the wire-backend
    /// refusal — the Rust variants `HTTPServer` and `HttpServer` compile.
    #[test]
    fn ridl_149_union_arms_colliding_under_snake_case_only_are_refused() {
        let checked = check_source("app", &union_source("HTTPServer", "httpServer"));
        assert_eq!(
            codes(&checked),
            vec!["RIDL-149"],
            "got: {:?}",
            checked.diagnostics
        );
    }

    /// Row 4: a union whose arms collide under neither transform draws
    /// nothing.
    #[test]
    fn ridl_149_union_arms_that_do_not_collide_are_accepted() {
        let checked = check_source("app", &union_source("httpServer", "fanLevel"));
        assert!(codes(&checked).is_empty(), "got: {:?}", checked.diagnostics);
    }

    /// A `reserved` arm holds an ordinal and emits no variant, so it is not
    /// in the namespace the transforms project into — `emit_union` skips it
    /// the same way.
    #[test]
    fn ridl_149_a_reserved_union_arm_is_not_in_the_checked_namespace() {
        let checked = check_source(
            "app",
            "package app\n\
             struct A { v : Counter }\n\
             type Counter : integer [0..255]\n\
             union U { reserved fooBar, foo_bar : A }\n",
        );
        assert!(codes(&checked).is_empty(), "got: {:?}", checked.diagnostics);
    }

    // --- RIDL-149 names the transform that collided -----------------------

    /// The message hardcoded `snake_case`, which is false of a pair that
    /// collides under `camel_case` only. The two have different consequences
    /// — a `camel_case` collision is a Rust defect, a `snake_case` one a wire
    /// backend refusal — so the message names the transform that collided.
    #[test]
    fn ridl_149_names_the_transform_that_collided() {
        let both = check_source("app", &union_source("foo_bar", "fooBar"));
        let message = both.diagnostics[0].message.as_str();
        assert!(
            message.contains("`foo_bar` under the snake_case name transform")
                && message.contains("`FooBar` under the camel_case one"),
            "a pair colliding under both must name both: {message}"
        );

        let camel = check_source("app", &union_source("XY", "x_y"));
        let message = camel.diagnostics[0].message.as_str();
        assert!(
            message.contains("`XY` under the camel_case name transform"),
            "a camel_case-only collision must name camel_case: {message}"
        );
        assert!(
            !message.contains("snake_case"),
            "a camel_case-only collision must not claim a snake_case one: {message}"
        );

        let snake = check_source("app", &union_source("HTTPServer", "httpServer"));
        let message = snake.diagnostics[0].message.as_str();
        assert!(
            message.contains("`http_server` under the snake_case name transform"),
            "a snake_case-only collision must name snake_case: {message}"
        );
        assert!(
            !message.contains("camel_case"),
            "a snake_case-only collision must not claim a camel_case one: {message}"
        );
    }

    /// The one secondary label of `diagnostic`, or a panic naming what is
    /// there. RIDL-149 always carries exactly one.
    fn only_label(diagnostic: &Diagnostic) -> &str {
        let [label] = diagnostic.labels.as_slice() else {
            panic!(
                "RIDL-149 carries exactly one secondary label, got: {:?}",
                diagnostic.labels
            );
        };
        label.message.as_str()
    }

    /// The secondary label names the projection the message reports, for each
    /// of the three forms. The message test above reads `.message` only, so a
    /// label that reported the other transform — "`XY` becomes `xy` here" on
    /// a camel_case-only collision, which is false — would pass it.
    #[test]
    fn ridl_149_labels_the_earlier_arm_with_the_projection_that_collided() {
        let both = check_source("app", &union_source("foo_bar", "fooBar"));
        assert_eq!(
            only_label(&both.diagnostics[0]),
            "`foo_bar` becomes `foo_bar` and `FooBar` here"
        );

        let camel = check_source("app", &union_source("x_y", "XY"));
        assert_eq!(only_label(&camel.diagnostics[0]), "`x_y` becomes `XY` here");

        let snake = check_source("app", &union_source("HTTPServer", "httpServer"));
        assert_eq!(
            only_label(&snake.diagnostics[0]),
            "`HTTPServer` becomes `http_server` here"
        );
    }

    /// A near miss for the four rows above. The two transforms are not one
    /// merged transform: a check keyed on `name.to_lowercase().replace('_',
    /// "")` satisfies every row of decision D's table and the message test,
    /// and it over-rejects — `ab_c` and `a_bc` share `abc` under it while
    /// `snake_case` gives `ab_c` and `a_bc` and `camel_case` gives `AbC` and
    /// `ABc`. The pair is accepted.
    #[test]
    fn ridl_149_a_pair_that_collides_only_under_a_merged_transform_is_accepted() {
        let checked = check_source("app", &union_source("ab_c", "a_bc"));
        assert!(codes(&checked).is_empty(), "got: {:?}", checked.diagnostics);
    }

    /// Three arms that collide under different transforms against different
    /// earlier arms. `x_y` collides with `XY` under `camel_case` alone, and
    /// `xY` then collides with `XY` under `camel_case` and with `x_y` under
    /// `snake_case` — two earlier arms, so two reports rather than one
    /// `Both`. Three diagnostics in all.
    #[test]
    fn ridl_149_an_arm_colliding_with_two_different_earlier_arms_reports_each() {
        let checked = check_source("app", &union_source_3("XY", "x_y", "xY"));
        assert_eq!(
            codes(&checked),
            vec!["RIDL-149", "RIDL-149", "RIDL-149"],
            "got: {:?}",
            checked.diagnostics
        );
        // The second arm against the first, under `camel_case` alone.
        assert!(
            checked.diagnostics[0]
                .message
                .contains("`x_y` and `XY` both become `XY` under the camel_case"),
            "got: {}",
            checked.diagnostics[0].message
        );
        // The third arm against the second under `snake_case`, and against
        // the first under `camel_case`. Neither is a `Both`, because the two
        // earlier arms are different arms.
        assert!(
            checked.diagnostics[1]
                .message
                .contains("`xY` and `x_y` both become `x_y` under the snake_case"),
            "got: {}",
            checked.diagnostics[1].message
        );
        assert!(
            checked.diagnostics[2]
                .message
                .contains("`xY` and `XY` both become `XY` under the camel_case"),
            "got: {}",
            checked.diagnostics[2].message
        );
    }

    /// The same branch reached through the other transform: `HTTPServer`
    /// collides with `httpServer` under `snake_case` alone, and `HTTP_Server`
    /// then collides with `httpServer` under `snake_case` and with
    /// `HTTPServer` under `camel_case`.
    #[test]
    fn ridl_149_a_third_arm_names_the_first_under_snake_and_the_second_under_camel() {
        let checked = check_source(
            "app",
            &union_source_3("httpServer", "HTTPServer", "HTTP_Server"),
        );
        assert_eq!(
            codes(&checked),
            vec!["RIDL-149", "RIDL-149", "RIDL-149"],
            "got: {:?}",
            checked.diagnostics
        );
        assert!(
            checked.diagnostics[1].message.contains(
                "`HTTP_Server` and `httpServer` both become `http_server` under the snake_case"
            ),
            "got: {}",
            checked.diagnostics[1].message
        );
        assert!(
            checked.diagnostics[2].message.contains(
                "`HTTP_Server` and `HTTPServer` both become `HTTPServer` under the camel_case"
            ),
            "got: {}",
            checked.diagnostics[2].message
        );
    }

    /// Three arms that all collide with the first under both transforms. Each
    /// later arm is reported once, against the arm that keeps the projected
    /// names — first wins in each map, so the third arm names the first and
    /// not the second.
    #[test]
    fn ridl_149_a_third_arm_colliding_with_the_first_under_both_is_reported_once() {
        let checked = check_source("app", &union_source_3("fooBar", "foo_bar", "FooBar"));
        assert_eq!(
            codes(&checked),
            vec!["RIDL-149", "RIDL-149"],
            "got: {:?}",
            checked.diagnostics
        );
        assert!(
            checked.diagnostics[1]
                .message
                .contains("`FooBar` and `fooBar` both become"),
            "got: {}",
            checked.diagnostics[1].message
        );
        assert_eq!(
            only_label(&checked.diagnostics[1]),
            "`fooBar` becomes `foo_bar` and `FooBar` here"
        );
    }

    /// An arm name repeated verbatim is not a collision after a transform —
    /// the transform did nothing — so it is held out of the projection maps
    /// and draws no RIDL-149, whose message would read "`foo` and `foo` both
    /// become `foo`". The exact-duplicate rule is TYPL-217 (driftsys/ridl#452),
    /// pinned in its own section below; this pins that RIDL-149 does not also
    /// claim the repeat.
    #[test]
    fn a_union_arm_repeated_verbatim_draws_no_ridl_149() {
        let checked = check_source("app", &union_source("foo", "foo"));
        assert_eq!(
            codes(&checked),
            vec!["TYPL-217"],
            "got: {:?}",
            checked.diagnostics
        );
        assert!(
            !checked.diagnostics[0].message.contains("become"),
            "no message describes a transform collision: {:?}",
            checked.diagnostics
        );
    }

    // --- RIDL-149 over an enum's values (ADR-0016, 2026-09-26 amendment) ---

    fn enum_source(first: &str, second: &str) -> String {
        format!("package app\nenum E {{ {first} = 0, {second} = 1 }}\n")
    }

    /// Three values, for the reports that must all name the first one.
    fn enum_source_3(first: &str, second: &str, third: &str) -> String {
        format!("package app\nenum E {{ {first} = 0, {second} = 1, {third} = 2 }}\n")
    }

    /// The pair differs under `snake_case` and collides under `pascal_case`:
    /// the Rust backend would emit the variant `CheckEngine` twice.
    #[test]
    fn ridl_149_enum_values_colliding_under_pascal_case_are_refused() {
        let checked = check_source("app", &enum_source("CHECK_ENGINE", "CHECK__ENGINE"));
        assert_eq!(
            codes(&checked),
            vec!["RIDL-149"],
            "got: {:?}",
            checked.diagnostics
        );
    }

    /// A pair that collides under `snake_case` collides under `pascal_case`
    /// too, and is refused once.
    #[test]
    fn ridl_149_enum_values_colliding_under_snake_case_are_refused_once() {
        let checked = check_source("app", &enum_source("checkEngine", "CHECK_ENGINE"));
        assert_eq!(
            codes(&checked),
            vec!["RIDL-149"],
            "got: {:?}",
            checked.diagnostics
        );
    }

    /// Letter case alone: `PARK` and `Park` both become `Park`.
    #[test]
    fn ridl_149_enum_values_differing_only_in_case_are_refused() {
        let checked = check_source("app", &enum_source("PARK", "Park"));
        assert_eq!(
            codes(&checked),
            vec!["RIDL-149"],
            "got: {:?}",
            checked.diagnostics
        );
    }

    #[test]
    fn ridl_149_enum_values_that_do_not_collide_are_accepted() {
        let checked = check_source("app", &enum_source("LOW_FUEL", "CHECK_ENGINE"));
        assert!(codes(&checked).is_empty(), "got: {:?}", checked.diagnostics);
    }

    /// `A_B` gives `AB` and `AB` gives `Ab`: distinct, so accepted. A check
    /// keyed on `name.to_lowercase().replace('_', "")` refuses this pair.
    #[test]
    fn ridl_149_enum_values_that_collide_only_under_a_merged_transform_are_accepted() {
        let checked = check_source("app", &enum_source("A_B", "AB"));
        assert!(codes(&checked).is_empty(), "got: {:?}", checked.diagnostics);
    }

    /// An open enum's generated code reserves the variant `Unknown` for an
    /// undeclared value, so a value whose `pascal_case` spelling is `Unknown`
    /// collides with it. A strict enum emits no such variant.
    #[test]
    fn ridl_149_a_value_spelled_unknown_collides_in_an_open_enum() {
        for value in ["UNKNOWN", "Unknown", "unknown"] {
            let checked = check_source("p", &format!("package p\nopen enum E {{ {value} = 0 }}\n"));
            assert_eq!(
                codes(&checked),
                vec!["RIDL-149"],
                "{value}: {:?}",
                checked.diagnostics
            );
            let message = &checked.diagnostics[0].message;
            assert!(message.contains("Unknown"), "{message}");
            assert!(message.contains("open enum"), "{message}");
        }
        let strict = check_source("p", "package p\nenum E { UNKNOWN = 0 }\n");
        assert!(codes(&strict).is_empty(), "got: {:?}", strict.diagnostics);
    }

    /// An open enum `E` generates the type `UnknownE`, so a declaration of
    /// that name in the same package collides with it, whatever its kind.
    /// Beside a strict enum the name is free.
    #[test]
    fn ridl_149_a_declaration_named_unknown_enum_collides_beside_an_open_enum() {
        for other in [
            "struct UnknownE {}",
            "type UnknownE : integer [0..1]",
            "const UnknownE : integer = 1",
        ] {
            let checked = check_source(
                "p",
                &format!("package p\nopen enum E {{ A = 0 }}\n{other}\n"),
            );
            assert_eq!(
                codes(&checked),
                vec!["RIDL-149"],
                "{other}: {:?}",
                checked.diagnostics
            );
            let message = &checked.diagnostics[0].message;
            assert!(message.contains("UnknownE"), "{message}");
            assert!(message.contains("open enum `E`"), "{message}");
        }
        // The order of the two declarations does not matter.
        let reversed = check_source(
            "p",
            "package p\nstruct UnknownE {}\nopen enum E { A = 0 }\n",
        );
        assert_eq!(
            codes(&reversed),
            vec!["RIDL-149"],
            "{:?}",
            reversed.diagnostics
        );
        let strict = check_source("p", "package p\nenum E { A = 0 }\nstruct UnknownE {}\n");
        assert!(codes(&strict).is_empty(), "got: {:?}", strict.diagnostics);
        // An open enum set generates no `Unknown` type.
        let set = check_source(
            "p",
            "package p\nopen enumset E { A = 0 }\nstruct UnknownE {}\n",
        );
        assert!(codes(&set).is_empty(), "got: {:?}", set.diagnostics);
    }

    /// An open enum `E` generates the TypeScript type `EValue`, so a
    /// declaration of that name in the same package collides with it. Beside
    /// a strict enum, or an open enum set, the name is free.
    #[test]
    fn ridl_149_a_declaration_named_enum_value_collides_beside_an_open_enum() {
        for other in [
            "struct EValue {}",
            "type EValue : integer [0..1]",
            "const EValue : integer = 1",
        ] {
            let checked = check_source(
                "p",
                &format!("package p\nopen enum E {{ A = 0 }}\n{other}\n"),
            );
            assert_eq!(
                codes(&checked),
                vec!["RIDL-149"],
                "{other}: {:?}",
                checked.diagnostics
            );
            let message = &checked.diagnostics[0].message;
            assert!(message.contains("EValue"), "{message}");
            assert!(message.contains("open enum `E`"), "{message}");
        }
        let strict = check_source("p", "package p\nenum E { A = 0 }\nstruct EValue {}\n");
        assert!(codes(&strict).is_empty(), "got: {:?}", strict.diagnostics);
        let set = check_source(
            "p",
            "package p\nopen enumset E { A = 0 }\nstruct EValue {}\n",
        );
        assert!(codes(&set).is_empty(), "got: {:?}", set.diagnostics);
    }

    /// An open enum set's generated code carries `unknown_bits` (Rust) and
    /// `unknownBits` (TypeScript) beside the bit constants, so a bit of either
    /// exact name collides with it. A bit
    /// name is used as declared, so only the exact spelling collides, and a
    /// strict enum set has no such accessor.
    #[test]
    fn ridl_149_a_bit_named_unknown_bits_collides_in_an_open_enum_set() {
        let checked = check_source("p", "package p\nopen enumset F { unknown_bits = 0 }\n");
        assert_eq!(
            codes(&checked),
            vec!["RIDL-149"],
            "{:?}",
            checked.diagnostics
        );
        assert!(checked.diagnostics[0].message.contains("unknown_bits"));
        let other = check_source("p", "package p\nopen enumset F { UNKNOWN_BITS = 0 }\n");
        assert!(codes(&other).is_empty(), "got: {:?}", other.diagnostics);
        let ts = check_source("p", "package p\nopen enumset F { unknownBits = 0 }\n");
        assert_eq!(codes(&ts), vec!["RIDL-149"], "{:?}", ts.diagnostics);
        assert!(ts.diagnostics[0].message.contains("unknownBits"));
        let ts_strict = check_source("p", "package p\nenumset F { unknownBits = 0 }\n");
        assert!(
            codes(&ts_strict).is_empty(),
            "got: {:?}",
            ts_strict.diagnostics
        );
        let strict = check_source("p", "package p\nenumset F { unknown_bits = 0 }\n");
        assert!(codes(&strict).is_empty(), "got: {:?}", strict.diagnostics);
    }

    /// A derived open enum set copies the values of its backing enum as bits,
    /// so a value spelled `unknownBits` collides as a declared bit does.
    #[test]
    fn ridl_149_unknown_bits_reservation_reaches_a_derived_open_enum_set() {
        let derived = check_source(
            "p",
            "package p\nenum E { unknownBits = 0 }\nopen enumset F : E\n",
        );
        assert_eq!(
            codes(&derived),
            vec!["RIDL-149"],
            "{:?}",
            derived.diagnostics
        );
        assert!(derived.diagnostics[0].message.contains("unknownBits"));
        let strict = check_source(
            "p",
            "package p\nenum E { unknownBits = 0 }\nenumset F : E\n",
        );
        assert!(codes(&strict).is_empty(), "got: {:?}", strict.diagnostics);
    }

    /// A `reserved` value emits no variant, so it is not in the namespace.
    #[test]
    fn ridl_149_a_reserved_enum_value_is_not_in_the_checked_namespace() {
        let checked = check_source(
            "app",
            "package app\nenum E { reserved CHECK__ENGINE, CHECK_ENGINE = 0 }\n",
        );
        assert!(codes(&checked).is_empty(), "got: {:?}", checked.diagnostics);
    }

    /// A value name repeated verbatim is not a transform collision; the
    /// exact-duplicate rule is TYPL-216 (driftsys/ridl#554), pinned in its
    /// own section below. This pins that RIDL-149 does not also claim it.
    #[test]
    fn ridl_149_does_not_report_an_enum_value_repeated_verbatim() {
        let checked = check_source("app", &enum_source("A", "A"));
        assert!(
            !codes(&checked).contains(&"RIDL-149"),
            "got: {:?}",
            checked.diagnostics
        );
    }

    /// The message and the label name the transform, the primary span covers
    /// the second value's name alone, not its `= 1`, and the secondary label's
    /// span covers the first value's name alone, not the second.
    #[test]
    fn ridl_149_names_pascal_case_for_an_enum_value() {
        let source = enum_source("CHECK_ENGINE", "CHECK__ENGINE");
        let checked = check_source("app", &source);
        let diagnostic = &checked.diagnostics[0];
        assert_eq!(
            diagnostic.message,
            "`CHECK__ENGINE` and `CHECK_ENGINE` both become `CheckEngine` under the \
             pascal_case name transform, so a target whose namespace is PascalCase would \
             carry one identifier twice. Rename one of them (ridl §16.4; ADR-0016 decision \
             3)"
        );
        assert_eq!(
            only_label(diagnostic),
            "`CHECK_ENGINE` becomes `CheckEngine` here"
        );
        let range = diagnostic.primary.range;
        assert_eq!(
            &source[usize::from(range.start())..usize::from(range.end())],
            "CHECK__ENGINE",
            "the span must cover exactly the second value's name",
        );
        let label_range = diagnostic.labels[0].span.range;
        assert_eq!(
            &source[usize::from(label_range.start())..usize::from(label_range.end())],
            "CHECK_ENGINE",
            "the secondary label's span must cover exactly the first value's name",
        );
    }

    /// Three values that all become `CheckEngine`. Each later value is
    /// reported against the value that keeps the projected name — the first
    /// one — so the third value names the first and not the second.
    #[test]
    fn ridl_149_a_third_enum_value_is_reported_against_the_first() {
        let checked = check_source(
            "app",
            &enum_source_3("checkEngine", "CHECK_ENGINE", "Check_Engine"),
        );
        let checked = without_missing_docs(checked);
        assert_eq!(
            codes(&checked),
            vec!["RIDL-149", "RIDL-149"],
            "got: {:?}",
            checked.diagnostics
        );
        assert!(
            checked.diagnostics[0]
                .message
                .starts_with("`CHECK_ENGINE` and `checkEngine` both become `CheckEngine`"),
            "got: {}",
            checked.diagnostics[0].message
        );
        assert!(
            checked.diagnostics[1]
                .message
                .starts_with("`Check_Engine` and `checkEngine` both become `CheckEngine`"),
            "got: {}",
            checked.diagnostics[1].message
        );
        for diagnostic in &checked.diagnostics {
            assert_eq!(
                only_label(diagnostic),
                "`checkEngine` becomes `CheckEngine` here"
            );
        }
    }

    /// A value with no explicit integer draws TYPL-203 and is skipped before
    /// the projection check reaches it: it emits no variant, so it is not in
    /// the namespace. The pair would otherwise collide under `pascal_case`.
    #[test]
    fn ridl_149_does_not_check_an_enum_value_skipped_for_a_missing_integer() {
        let checked = check_source(
            "app",
            "package app\nenum E { CHECK_ENGINE, CHECK__ENGINE = 1 }\n",
        );
        assert_eq!(
            codes(&checked),
            vec!["TYPL-203"],
            "got: {:?}",
            checked.diagnostics
        );
    }

    // --- TYPL-216: exact duplicate enum value name (issue #554) -----------

    /// An exact duplicate value name is a different mistake from a collision
    /// under the transform: the two names are already the same in source, so
    /// the transform did nothing, and RIDL-149's message ("both become …
    /// under the name transform") would be false of this input. TYPL-216
    /// covers it instead, and RIDL-149 must not also fire.
    #[test]
    fn typl_216_two_enum_values_with_the_same_name_are_refused() {
        let source = enum_source("A", "A");
        let checked = check_source("app", &source);
        assert_eq!(
            codes(&checked),
            vec!["TYPL-216"],
            "got: {:?}",
            checked.diagnostics
        );
        let diagnostic = &checked.diagnostics[0];
        assert_eq!(
            diagnostic.message,
            "`A` is already declared in this enum — a name identifies one value. \
             Rename or remove one of them (typl §8)"
        );
        assert_eq!(only_label(diagnostic), "`A` is declared here");
        assert_eq!(
            usize::from(diagnostic.primary.range.start()),
            source
                .rfind('A')
                .expect("the second value is in the source"),
            "the primary span is the repeat"
        );
        assert_eq!(
            usize::from(diagnostic.labels[0].span.range.start()),
            source.find('A').expect("the first value is in the source"),
            "the label points at the first declaration"
        );
    }

    /// Every repeat is reported against the first declaration, so the map
    /// keeps the first span and a later repeat does not replace it.
    #[test]
    fn typl_216_reports_every_repeat_against_the_first_declaration() {
        let source = enum_source_3("A", "A", "A");
        let checked = check_source("app", &source);
        let checked = without_missing_docs(checked);
        assert_eq!(
            codes(&checked),
            vec!["TYPL-216", "TYPL-216"],
            "got: {:?}",
            checked.diagnostics
        );
        let first = source.find('A').expect("the first value is in the source");
        let mut primaries = Vec::new();
        for diagnostic in &checked.diagnostics {
            assert_eq!(
                usize::from(diagnostic.labels[0].span.range.start()),
                first,
                "every repeat points at the first declaration"
            );
            primaries.push(usize::from(diagnostic.primary.range.start()));
        }
        assert!(
            first < primaries[0] && primaries[0] < primaries[1],
            "each report is on its own repeat, in order: {primaries:?}"
        );
    }

    /// The name check does not depend on the integers: a repeat whose integer
    /// is also a repeat, or is missing, draws TYPL-216 beside TYPL-203, so
    /// one edit pass sees both errors.
    #[test]
    fn typl_216_is_reported_beside_typl_203() {
        for source in [
            "package app\nenum E { A = 0, A = 0 }\n",
            "package app\nenum E { A = 0, A }\n",
        ] {
            let checked = check_source("app", source);
            assert_eq!(
                codes(&checked),
                vec!["TYPL-216", "TYPL-203"],
                "source: {source:?}, got: {:?}",
                checked.diagnostics
            );
        }
    }

    /// Three values, `A`, `A`, `a`, in that order: the second `A` is an
    /// exact duplicate of the first (TYPL-216), and `a` is a transform-only
    /// collision against the first `A` under `pascal_case`. The check keeps
    /// one projection map, keyed on the `pascal_case` projection. The code
    /// list pins that the second `A` is not sent through the projection
    /// check: if it were, it would draw a RIDL-149 of its own. The label pins
    /// that the second `A` is not inserted into the map either: an
    /// overwriting insert of it would replace the first `A`'s entry, leave
    /// the code list unchanged, and move the label to the second `A`. `a` is
    /// lower case, so searching for `A` cannot match it.
    #[test]
    fn typl_216_and_ridl_149_both_report_in_declaration_order() {
        let source = enum_source_3("A", "A", "a");
        let checked = check_source("app", &source);
        assert_eq!(
            codes(&checked),
            vec!["TYPL-216", "RIDL-149"],
            "got: {:?}",
            checked.diagnostics
        );
        let first = source.find('A').expect("the first value is in the source");
        let label = &checked.diagnostics[1].labels[0];
        assert_eq!(
            usize::from(label.span.range.start()),
            first,
            "`a` must be compared against the first `A`, not the second"
        );
    }

    /// The duplicate is reported, not dropped: both values still lower, so
    /// the message claims no winner. Asserted over the IR, because no
    /// diagnostic can show it.
    #[test]
    fn typl_216_reports_the_duplicate_without_dropping_it() {
        let checked = check_source("app", &enum_source("A", "A"));
        assert_eq!(codes(&checked), vec!["TYPL-216"]);
        let values: Vec<(&str, i64)> = enum_def(&checked, "E")
            .values
            .iter()
            .map(|value| (value.name.as_str(), value.value))
            .collect();
        assert_eq!(values, vec![("A", 0), ("A", 1)]);
    }

    // --- TYPL-217: exact duplicate union arm name (issue #452) ------------

    /// The reproduction from driftsys/ridl#452: two arms named `fooBar`,
    /// spelled identically, passed the checker and the Rust backend emitted
    /// the variant `FooBar` twice (rustc E0428). The two names are already
    /// the same in source, so the transform did nothing and RIDL-149's
    /// message would be false of this input. TYPL-217 covers it instead, and
    /// RIDL-149 must not also fire.
    #[test]
    fn typl_217_two_union_arms_with_the_same_name_are_refused() {
        let checked = check_source("app", &union_source("fooBar", "fooBar"));
        assert_eq!(
            codes(&checked),
            vec!["TYPL-217"],
            "got: {:?}",
            checked.diagnostics
        );
        assert!(checked.diagnostics[0].message.contains("fooBar"));
    }

    /// The primary span is the repeated name, and the label points at the
    /// first declaration, as TYPL-215 and TYPL-216 report.
    #[test]
    fn typl_217_reports_the_repeat_against_the_first_declaration() {
        let source = union_source("fooBar", "fooBar");
        let checked = check_source("app", &source);
        assert_eq!(codes(&checked), vec!["TYPL-217"]);
        let first = source
            .find("fooBar")
            .expect("the first arm is in the source");
        let second = first
            + 1
            + source[first + 1..]
                .find("fooBar")
                .expect("the second arm is in the source");
        let diagnostic = &checked.diagnostics[0];
        assert_eq!(
            usize::from(diagnostic.primary.range.start()),
            second,
            "the primary span is the repeat"
        );
        assert_eq!(
            usize::from(diagnostic.primary.range.end()),
            second + "fooBar".len(),
            "the primary span is the repeated name alone"
        );
        assert_eq!(
            usize::from(diagnostic.labels[0].span.range.start()),
            first,
            "the label points at the first declaration"
        );
    }

    /// Three arms in which the second is an exact duplicate of the first
    /// (TYPL-217) and the third is a transform-only collision against the
    /// first (RIDL-149). The second arm never reaches the projection maps,
    /// so the third is compared against the first, not the second.
    ///
    /// Two cases, because RIDL-149 takes its label from one map only:
    /// `fooBar`, `fooBar`, `foo_bar` collides under both transforms, and the
    /// label then comes from the `snake_case` map; `XY`, `XY`, `x_y` collides
    /// under `camel_case` only, so its label comes from the `camel_case` map.
    #[test]
    fn typl_217_and_ridl_149_both_report_in_declaration_order() {
        for (repeated, colliding) in [("fooBar", "foo_bar"), ("XY", "x_y")] {
            let source = union_source_3(repeated, repeated, colliding);
            let checked = check_source("app", &source);
            assert_eq!(
                codes(&checked),
                vec!["TYPL-217", "RIDL-149"],
                "{repeated}: got: {:?}",
                checked.diagnostics
            );
            // The code set alone does not pin which arm the RIDL-149 label
            // names. If the repeat overwrote the first arm's entry in a
            // projection map, the set would be the same and the label would
            // name the second arm. The colliding name has an underscore, so
            // searching for the repeated name cannot match it.
            let first = source
                .find(&format!("{{ {repeated} :"))
                .expect("the first arm is in the source")
                + 2;
            let label = &checked.diagnostics[1].labels[0];
            assert_eq!(
                usize::from(label.span.range.start()),
                first,
                "`{colliding}` must be compared against the first `{repeated}`, not the second"
            );
        }
    }

    /// The same name three times reports twice, and every report points back
    /// at the first declaration: the map records the first and is never
    /// overwritten by a later duplicate.
    #[test]
    fn typl_217_reports_every_repeat_against_the_first_declaration() {
        let source = union_source_3("fooBar", "fooBar", "fooBar");
        let checked = check_source("app", &source);
        let checked = without_missing_docs(checked);
        assert_eq!(
            codes(&checked),
            vec!["TYPL-217", "TYPL-217"],
            "got: {:?}",
            checked.diagnostics
        );
        let first = source
            .find("fooBar")
            .expect("the first arm is in the source");
        for diagnostic in &checked.diagnostics {
            assert_eq!(
                usize::from(diagnostic.labels[0].span.range.start()),
                first,
                "every repeat points at the first declaration"
            );
        }
    }

    /// Two arms whose names are distinct in source, and distinct under both
    /// transforms, draw nothing.
    #[test]
    fn typl_217_does_not_fire_for_two_distinct_arm_names() {
        let checked = check_source("app", &union_source("foo", "bar"));
        assert!(codes(&checked).is_empty(), "got: {:?}", checked.diagnostics);
    }

    /// An `error union` declared in a `.ridl` file lowers through the same
    /// arm list, so the rule holds there too.
    #[test]
    fn typl_217_refuses_a_repeated_arm_in_a_ridl_error_union() {
        let checked = check_ridl(
            "app",
            "package app\n\
             error struct A { code : Counter }\n\
             error struct B { code : Counter }\n\
             type Counter : integer [0..255]\n\
             error union Fault { lost : A, lost : B }\n",
        );
        assert_eq!(
            codes(&checked),
            vec!["TYPL-217"],
            "got: {:?}",
            checked.diagnostics
        );
    }

    /// The duplicate is reported, not dropped: both arms still lower, each
    /// with its own ordinal, so the message claims no winner.
    #[test]
    fn typl_217_reports_the_duplicate_without_dropping_it() {
        let checked = check_source("app", &union_source("fooBar", "fooBar"));
        assert_eq!(codes(&checked), vec!["TYPL-217"]);
        let arms = &union_def(&checked, "U").arms;
        assert_eq!(
            arms.iter()
                .map(|arm| (arm.name.as_str(), arm.ordinal))
                .collect::<Vec<_>>(),
            vec![("fooBar", 1), ("fooBar", 2)],
        );
    }

    /// The member, parameter and struct-field namespaces are checked under
    /// `snake_case` alone, so their message names that transform and no
    /// other.
    #[test]
    fn ridl_149_over_a_struct_field_names_snake_case_alone() {
        let checked = check_source(
            "app",
            "package app\n\
             struct Reading {\n\
               vinNumber : integer [0..1]\n\
               vin_number : integer [0..1]\n\
             }\n",
        );
        let message = checked.diagnostics[0].message.as_str();
        assert!(
            message.contains("`vin_number` under the snake_case name transform"),
            "got: {message}"
        );
        assert!(!message.contains("camel_case"), "got: {message}");
    }

    // --- RIDL-149 over struct fields (ADR-0016 decision 4) ----------------

    /// ADR-0016 decision 4: struct fields join the transform and RIDL-149 in
    /// the commit that starts projecting them, which is the proto3 backend.
    #[test]
    fn ridl_149_two_struct_fields_colliding_after_the_transform_are_refused() {
        let checked = check_source(
            "app",
            "package app\n\
             struct Reading {\n\
               vinNumber : integer [0..1]\n\
               vin_number : integer [0..1]\n\
             }\n",
        );
        assert_eq!(
            codes(&checked),
            vec!["RIDL-149"],
            "got: {:?}",
            checked.diagnostics
        );
        assert!(checked.diagnostics[0].message.contains("vin_number"));
    }

    #[test]
    fn ridl_149_struct_fields_that_do_not_collide_are_accepted() {
        let checked = check_source(
            "app",
            "package app\n\
             struct Reading {\n\
               vinNumber : integer [0..1]\n\
               engineTemp : integer [0..1]\n\
             }\n",
        );
        assert!(codes(&checked).is_empty(), "got: {:?}", checked.diagnostics);
    }

    #[test]
    fn ridl_149_does_not_check_the_names_a_backend_derives_from_a_field() {
        let checked = without_missing_docs(check_source(
            "app",
            "package app\n\
             type Speed : integer [0..250]\n\
             struct Reading {\n\
               x : Speed?\n\
               hasX : Speed\n\
               start : Speed\n\
               startAt : Speed\n\
               head : Speed\n\
               t : (y : Speed?, hasY : Speed)\n\
             }\n",
        ));
        assert!(codes(&checked).is_empty(), "got: {:?}", checked.diagnostics);
    }

    /// A field that both re-declares a `reserved` name and collides under the
    /// transform reports both diagnostics, matching how the interface-member
    /// check orders its own.
    #[test]
    fn ridl_149_and_typl_210_both_report_on_one_struct() {
        let checked = check_source(
            "app",
            "package app\n\
             struct Reading {\n\
               reserved vinNumber\n\
               vinNumber : integer [0..1]\n\
               vin_number : integer [0..1]\n\
             }\n",
        );
        assert_eq!(
            codes(&checked),
            vec!["TYPL-210", "RIDL-149"],
            "got: {:?}",
            checked.diagnostics
        );
    }

    // --- TYPL-215: exact duplicate struct field name (issue #244) ---------

    /// An exact duplicate field name is a different mistake from a collision
    /// under the transform: the two names are already the same in source, so
    /// the transform did nothing, and RIDL-149's message ("both become …
    /// under the name transform") would be false of this input. TYPL-215
    /// covers it instead, and RIDL-149 must not also fire.
    #[test]
    fn typl_215_two_struct_fields_with_the_same_name_are_refused() {
        let checked = check_source(
            "app",
            "package app\n\
             struct Reading {\n\
               value : integer [0..1]\n\
               value : integer [0..1]\n\
             }\n",
        );
        assert_eq!(
            codes(&checked),
            vec!["TYPL-215"],
            "got: {:?}",
            checked.diagnostics
        );
        assert_eq!(
            checked.diagnostics[0].message,
            "`value` is already declared in this struct — a name identifies one field. \
             Rename or remove one of them (typl §7)"
        );
    }

    /// Two field names distinct in source that only collide after the
    /// transform still draw RIDL-149, not TYPL-215 — this fix must not change
    /// that behaviour.
    #[test]
    fn ridl_149_still_fires_alone_for_a_transform_only_collision() {
        let checked = check_source(
            "app",
            "package app\n\
             struct Reading {\n\
               parseHTTPResponse : integer [0..1]\n\
               parseHttpResponse : integer [0..1]\n\
             }\n",
        );
        assert_eq!(
            codes(&checked),
            vec!["RIDL-149"],
            "got: {:?}",
            checked.diagnostics
        );
    }

    /// Three fields, `value`, `value`, `Value`, in that order: the second
    /// `value` is an exact duplicate of the first (TYPL-215), and `Value` is
    /// a transform-only collision against the first `value` (RIDL-149) — the
    /// second `value` never reaches the projection map, so `Value` is
    /// compared against the first `value`, not the second.
    #[test]
    fn typl_215_and_ridl_149_both_report_in_declaration_order() {
        let source = "package app\n\
             struct Reading {\n\
               value : integer [0..1]\n\
               value : integer [0..1]\n\
               Value : integer [0..1]\n\
             }\n";
        let checked = check_source("app", source);
        assert_eq!(
            codes(&checked),
            vec!["TYPL-215", "RIDL-149"],
            "got: {:?}",
            checked.diagnostics
        );
        // Which `value` RIDL-149 points at is the whole ordering guarantee,
        // and the code set alone does not pin it. The check keeps one
        // projection map, keyed on the `snake_case` projection. An
        // overwriting insert of the repeat into that map (one that replaced
        // the first `value`'s entry) would leave the code set unchanged and
        // move this label to the second `value`. A repeat sent through the
        // projection check instead would draw a RIDL-149 of its own, which
        // the code list catches. `Value` is capitalised, so searching for
        // `value` cannot match it.
        let first = source
            .find("value")
            .expect("the first field is in the source");
        let label = &checked.diagnostics[1].labels[0];
        assert_eq!(
            usize::from(label.span.range.start()),
            first,
            "`Value` must be compared against the first `value`, not the second"
        );
    }

    /// The duplicate is reported, not dropped: both fields still lower, so
    /// the message claims no winner. Asserted over the IR, because no
    /// diagnostic can show it.
    #[test]
    fn typl_215_reports_the_duplicate_without_dropping_it() {
        let checked = check_source(
            "app",
            "package app\n\
             struct Reading {\n\
               value : integer [0..1]\n\
               value : integer [0..1]\n\
             }\n",
        );
        assert_eq!(codes(&checked), vec!["TYPL-215"]);
        let members = &struct_def(&checked, "Reading").members;
        assert_eq!(
            members.len(),
            2,
            "both fields still lower — this check reports and does not drop"
        );
        // Cardinality alone would also hold if the second field were dropped
        // and the first lowered twice. The ordinals distinguish the two: they
        // are 1-based declaration order (typl §7.4), so a clone of the first
        // would carry ordinal 1 twice.
        let ordinals: Vec<u32> = members
            .iter()
            .filter_map(|member| match &member.member {
                Some(v2::struct_member::Member::Field(field)) => Some(field.ordinal),
                _ => None,
            })
            .collect();
        assert_eq!(ordinals, vec![1, 2], "each declaration lowers as itself");
    }

    /// The same name three times reports twice, and every report points back
    /// at the first declaration: the map records the first and is never
    /// overwritten by a later duplicate.
    #[test]
    fn typl_215_reports_every_repeat_against_the_first_declaration() {
        let source = "package app\n\
             struct Reading {\n\
               value : integer [0..1]\n\
               value : integer [0..1]\n\
               value : integer [0..1]\n\
             }\n";
        let checked = check_source("app", source);
        let checked = without_missing_docs(checked);
        assert_eq!(
            codes(&checked),
            vec!["TYPL-215", "TYPL-215"],
            "got: {:?}",
            checked.diagnostics
        );
        let first = source
            .find("value")
            .expect("the first field is in the source");
        for diagnostic in &checked.diagnostics {
            assert_eq!(
                usize::from(diagnostic.labels[0].span.range.start()),
                first,
                "every repeat points at the first declaration"
            );
            assert!(
                usize::from(diagnostic.primary.range.start()) > first,
                "the primary span is the repeat, not the first declaration"
            );
        }
    }

    // --- TYPL-215: exact duplicate tuple field name (issue #449) ----------

    /// A tuple's field names are unique within the tuple, as a struct's are
    /// (typl §11): two fields named `a` draw TYPL-215, with the primary span
    /// on the second `a` and the label on the first.
    #[test]
    fn typl_215_two_tuple_fields_with_the_same_name_are_refused() {
        let source = "package app\n\
             type Speed : integer [0..250]\n\
             struct Reading {\n\
               bounds : (a : Speed, a : Speed)\n\
             }\n";
        let checked = check_source("app", source);
        assert_eq!(
            codes(&checked),
            vec!["TYPL-215"],
            "got: {:?}",
            checked.diagnostics
        );
        let first = source
            .find("(a :")
            .expect("the first field is in the source")
            + 1;
        let second = source
            .find(", a :")
            .expect("the second field is in the source")
            + 2;
        let diagnostic = &checked.diagnostics[0];
        // Start and end: each span covers the field's name and nothing more.
        let span = |range: TextRange| (usize::from(range.start()), usize::from(range.end()));
        assert_eq!(
            span(diagnostic.primary.range),
            (second, second + 1),
            "the primary span is the repeat's name"
        );
        assert_eq!(
            span(diagnostic.labels[0].span.range),
            (first, first + 1),
            "the label is the first declaration's name"
        );
        assert_eq!(
            diagnostic.message,
            "`a` is already declared in this tuple — a name identifies one field. \
             Rename or remove one of them (typl §11)"
        );
    }

    /// Each tuple is a name scope of its own: a tuple field may share its
    /// name with a field of the enclosing struct, and a nested tuple may
    /// reuse the names of the tuple around it.
    #[test]
    fn typl_215_each_tuple_is_its_own_name_scope() {
        let checked = check_source(
            "app",
            "package app\n\
             type Speed : integer [0..250]\n\
             struct Reading {\n\
               a : Speed\n\
               bounds : (a : Speed, b : (a : Speed, b : Speed))\n\
               limits : (a : Speed, b : Speed)\n\
             }\n",
        );
        assert_eq!(
            codes(&checked),
            Vec::<&str>::new(),
            "got: {:?}",
            checked.diagnostics
        );
    }

    /// A tuple is checked wherever it is written: as an array's element, as
    /// an optional's inner type, and nested inside another tuple.
    #[test]
    fn typl_215_a_duplicate_in_a_nested_tuple_is_refused() {
        for field in [
            "bounds : [(a : Speed, a : Speed); 4]",
            "bounds : (a : Speed, a : Speed)?",
            "bounds : (outer : (a : Speed, a : Speed), b : Speed)",
        ] {
            let checked = check_source(
                "app",
                &format!(
                    "package app\n\
                     type Speed : integer [0..250]\n\
                     struct Reading {{\n  {field}\n}}\n"
                ),
            );
            assert_eq!(
                codes(&checked),
                vec!["TYPL-215"],
                "{field}: got {:?}",
                checked.diagnostics
            );
        }
    }

    /// The comparison is exact and case-sensitive, as for a struct's fields:
    /// `a` and `A` are two names.
    #[test]
    fn typl_215_tuple_field_names_that_differ_in_case_are_not_a_repeat() {
        let checked = check_source(
            "app",
            "package app\n\
             type Speed : integer [0..250]\n\
             struct Reading {\n\
               bounds : (a : Speed, A : Speed)\n\
             }\n",
        );
        assert!(
            !codes(&checked).contains(&"TYPL-215"),
            "got: {:?}",
            checked.diagnostics
        );
    }

    /// The same tuple field name three times reports twice, and both reports
    /// point back at the first field: the tuple's map records the first
    /// declaration and a later repeat never overwrites it.
    #[test]
    fn typl_215_reports_every_tuple_repeat_against_the_first_field() {
        let source = "package app\n\
             type Speed : integer [0..250]\n\
             struct Reading {\n\
               bounds : (a : Speed, a : Speed, a : Speed)\n\
             }\n";
        let checked = check_source("app", source);
        let checked = without_missing_docs(checked);
        assert_eq!(
            codes(&checked),
            vec!["TYPL-215", "TYPL-215"],
            "got: {:?}",
            checked.diagnostics
        );
        let first = source
            .find("(a :")
            .expect("the first field is in the source")
            + 1;
        for diagnostic in &checked.diagnostics {
            assert_eq!(
                usize::from(diagnostic.labels[0].span.range.start()),
                first,
                "every repeat points at the first field"
            );
        }
    }

    /// The duplicate tuple field is reported, not dropped: both fields still
    /// lower, as they do in a struct. Asserted over the IR, because no
    /// diagnostic can show it.
    #[test]
    fn typl_215_reports_a_duplicate_tuple_field_without_dropping_it() {
        let checked = check_source(
            "app",
            "package app\n\
             type Speed : integer [0..250]\n\
             struct Reading {\n\
               bounds : (a : Speed, a : Speed)\n\
             }\n",
        );
        assert_eq!(codes(&checked), vec!["TYPL-215"]);
        let Some(v2::struct_member::Member::Field(field)) =
            &struct_def(&checked, "Reading").members[0].member
        else {
            panic!("`bounds` is not a field");
        };
        let Some(v2::field_type::Kind::Tuple(tuple)) = &field.r#type.as_ref().unwrap().kind else {
            panic!("`bounds` is not a tuple");
        };
        let names: Vec<&str> = tuple.fields.iter().map(|f| f.name.as_str()).collect();
        assert_eq!(
            names,
            vec!["a", "a"],
            "both fields still lower — this check reports and does not drop"
        );
    }

    /// A query's tuple return lowers through the same code as a field's tuple
    /// type, so an exact duplicate in it draws TYPL-215 too.
    #[test]
    fn typl_215_a_query_returning_a_duplicate_tuple_field_is_refused() {
        let checked = check_ridl(
            "app",
            &format!(
                "{PRELUDE}interface Svc {{\n  query range() : (a : Speed, a : Speed) @[..50ms]\n}}\n"
            ),
        );
        assert_eq!(
            codes(&checked),
            vec!["TYPL-215"],
            "got: {:?}",
            checked.diagnostics
        );
        assert!(
            checked.diagnostics[0]
                .message
                .contains("in this tuple — a name identifies one field"),
            "got: {}",
            checked.diagnostics[0].message
        );
    }

    // --- RIDL-149: tuple members under snake_case -----------------------

    /// A tuple collision reports both source names and keeps both fields.
    #[test]
    fn ridl_149_two_tuple_fields_equal_under_snake_case_are_refused() {
        let source = "package app\n\
             type Speed : integer [0..250]\n\
             struct Reading {\n\
               bounds : (minSpeed : Speed, min_speed : Speed)\n\
             }\n";
        let checked = without_missing_docs(check_source("app", source));
        assert_eq!(codes(&checked), vec!["RIDL-149"]);
        let diagnostic = &checked.diagnostics[0];
        let first = source.find("minSpeed").unwrap();
        let second = source.find("min_speed").unwrap();
        let span = |range: TextRange| (usize::from(range.start()), usize::from(range.end()));
        assert_eq!(
            span(diagnostic.primary.range),
            (second, second + "min_speed".len())
        );
        assert_eq!(
            span(diagnostic.labels[0].span.range),
            (first, first + "minSpeed".len())
        );
        assert_eq!(
            diagnostic.message,
            "`min_speed` and `minSpeed` both become `min_speed` under the snake_case name transform, \
             so a target whose namespace is snake_case would carry one identifier twice. \
             Rename one of them (ridl §16.4; ADR-0016 decision 3)"
        );
        assert_eq!(
            only_label(diagnostic),
            "`minSpeed` becomes `min_speed` here"
        );
        let Some(v2::struct_member::Member::Field(field)) =
            &struct_def(&checked, "Reading").members[0].member
        else {
            panic!("`bounds` is not a field");
        };
        let Some(v2::field_type::Kind::Tuple(tuple)) = &field.r#type.as_ref().unwrap().kind else {
            panic!("`bounds` is not a tuple");
        };
        let names: Vec<&str> = tuple
            .fields
            .iter()
            .map(|field| field.name.as_str())
            .collect();
        assert_eq!(names, vec!["minSpeed", "min_speed"]);
    }

    /// Every tuple position uses the same projection check.
    #[test]
    fn ridl_149_a_tuple_collision_is_refused_wherever_the_tuple_is_written() {
        for field in [
            "bounds : [(minSpeed : Speed, min_speed : Speed); 4]",
            "bounds : (minSpeed : Speed, min_speed : Speed)?",
            "bounds : (outer : (minSpeed : Speed, min_speed : Speed), b : Speed)",
        ] {
            let checked = without_missing_docs(check_source(
                "app",
                &format!(
                    "package app\ntype Speed : integer [0..250]\nstruct Reading {{\n  {field}\n}}\n"
                ),
            ));
            assert_eq!(
                codes(&checked),
                vec!["RIDL-149"],
                "{field}: {:?}",
                checked.diagnostics
            );
        }
        let checked = without_missing_docs(check_ridl(
            "app",
            &format!(
                "{PRELUDE}interface Svc {{\n  query range() : (minSpeed : Speed, min_speed : Speed) @[..50ms]\n}}\n"
            ),
        ));
        assert_eq!(
            codes(&checked),
            vec!["RIDL-149"],
            "{:?}",
            checked.diagnostics
        );
    }

    /// Struct fields and each nested tuple have separate projection scopes.
    #[test]
    fn ridl_149_each_tuple_is_its_own_projection_scope() {
        let checked = without_missing_docs(check_source(
            "app",
            "package app\n\
             type Speed : integer [0..250]\n\
             struct Reading {\n\
               minSpeed : Speed\n\
               bounds : (min_speed : Speed, inner : (minSpeed : Speed, b : Speed))\n\
             }\n",
        ));
        assert!(
            !codes(&checked).contains(&"RIDL-149"),
            "{:?}",
            checked.diagnostics
        );
    }

    /// An exact repeat after a projection collision draws only TYPL-215.
    #[test]
    fn ridl_149_a_tuple_repeat_after_a_collision_is_typl_215() {
        let checked = without_missing_docs(check_source(
            "app",
            "package app\n\
             type Speed : integer [0..250]\n\
             struct Reading {\n\
               bounds : (minSpeed : Speed, min_speed : Speed, minSpeed : Speed)\n\
             }\n",
        ));
        assert_eq!(codes(&checked), vec!["RIDL-149", "TYPL-215"]);
    }

    // --- RIDL-413: exact duplicate parameter name (issue #244) -------------

    /// The parameter-list counterpart of TYPL-215: two parameters named
    /// `value` are an exact duplicate, and RIDL-149's transform-collision
    /// message would be false of this input.
    #[test]
    fn ridl_413_two_parameters_with_the_same_name_are_refused() {
        let checked = check_ridl(
            "app",
            &format!(
                "{PRELUDE}interface Svc {{\n  command setBoth(value : Speed, value : Speed) \
                 @[..500ms]\n}}\n"
            ),
        );
        assert_eq!(
            codes(&checked),
            vec!["RIDL-413"],
            "got: {:?}",
            checked.diagnostics
        );
        assert!(checked.diagnostics[0].message.contains("value"));
    }

    /// Two parameter names distinct in source that only collide after the
    /// transform still draw RIDL-149, not RIDL-413.
    #[test]
    fn ridl_149_still_fires_alone_for_a_parameter_transform_only_collision() {
        let checked = check_ridl(
            "app",
            &format!(
                "{PRELUDE}interface Svc {{\n  command setBoth(parseHTTPResponse : Speed, \
                 parseHttpResponse : Speed) @[..500ms]\n}}\n"
            ),
        );
        assert_eq!(
            codes(&checked),
            vec!["RIDL-149"],
            "got: {:?}",
            checked.diagnostics
        );
    }

    /// Three parameters, `value`, `value`, `Value`, in that order: the same
    /// ordering guarantee as the struct-field case, over a parameter list.
    #[test]
    fn ridl_413_and_ridl_149_both_report_in_declaration_order() {
        let source = format!(
            "{PRELUDE}interface Svc {{\n  command setBoth(value : Speed, value : Speed, \
             Value : Speed) @[..500ms]\n}}\n"
        );
        let checked = check_ridl("app", &source);
        assert_eq!(
            codes(&checked),
            vec!["RIDL-413", "RIDL-149"],
            "got: {:?}",
            checked.diagnostics
        );
        // As in the struct-field case, the code set alone does not pin which
        // `value` RIDL-149 compares against. `PRELUDE` is searched too, so
        // the offset is taken from the parameter list rather than the file.
        let list = source
            .find("setBoth(")
            .expect("the parameter list is in the source");
        let first = list
            + source[list..]
                .find("value")
                .expect("the first parameter is in the list");
        let label = &checked.diagnostics[1].labels[0];
        assert_eq!(
            usize::from(label.span.range.start()),
            first,
            "`Value` must be compared against the first `value`, not the second"
        );
    }

    /// The parameter counterpart of the no-drop contract: both parameters
    /// still lower, so the message claims no winner. The two carry different
    /// types, because a `Param` has no ordinal to tell one from the other —
    /// cardinality alone would also hold if the second were dropped and the
    /// first lowered twice.
    #[test]
    fn ridl_413_reports_the_duplicate_without_dropping_it() {
        let checked = check_ridl(
            "app",
            &format!(
                "{PRELUDE}type Ratio: float [0.0..1.0 step 0.1]\n\
                 interface Svc {{\n  command setBoth(value : Speed, value : Ratio) \
                 @[..500ms]\n}}\n"
            ),
        );
        assert_eq!(codes(&checked), vec!["RIDL-413"]);
        let Some(v2::decl::Kind::CommandDef(command)) = &interaction(&checked, "setBoth").kind
        else {
            panic!("`setBoth` is not a command");
        };
        assert_eq!(
            command.params.len(),
            2,
            "both parameters still lower — this check reports and does not drop"
        );
        let types: Vec<&str> = command
            .params
            .iter()
            .filter_map(|param| match param.r#type.as_ref()?.kind.as_ref()? {
                v2::field_type::Kind::Named(name) => Some(name.as_str()),
                _ => None,
            })
            .collect();
        assert_eq!(
            types,
            vec!["Speed", "Ratio"],
            "each declaration lowers as itself"
        );
    }

    /// The parameter counterpart of the first-declaration rule: the same name
    /// three times reports twice, and every report points back at the first
    /// parameter. Without this the struct side is pinned and the parameter
    /// side is not — swapping the two spans in `duplicate_param` would leave
    /// every other parameter test passing.
    #[test]
    fn ridl_413_reports_every_repeat_against_the_first_declaration() {
        let source = format!(
            "{PRELUDE}interface Svc {{\n  command setBoth(value : Speed, value : Speed, \
             value : Speed) @[..500ms]\n}}\n"
        );
        let checked = check_ridl("app", &source);
        let checked = without_missing_docs(checked);
        assert_eq!(
            codes(&checked),
            vec!["RIDL-413", "RIDL-413"],
            "got: {:?}",
            checked.diagnostics
        );
        let list = source
            .find("setBoth(")
            .expect("the parameter list is in the source");
        let first = list
            + source[list..]
                .find("value")
                .expect("the first parameter is in the list");
        for diagnostic in &checked.diagnostics {
            assert_eq!(
                usize::from(diagnostic.labels[0].span.range.start()),
                first,
                "every repeat points at the first declaration"
            );
            assert!(
                usize::from(diagnostic.primary.range.start()) > first,
                "the primary span is the repeat, not the first declaration"
            );
        }
    }

    // --- TYPL-212/213/214: error vocabulary and result unions -------------

    #[test]
    fn typl_212_error_on_a_type_definition() {
        let checked = check_source("app", "package app\nerror type X : integer [0..1]\n");
        assert_eq!(codes(&checked), vec!["TYPL-212"]);
    }

    #[test]
    fn typl_212_error_on_a_constant() {
        let checked = check_source("app", "package app\nerror const LIMIT: integer = 1\n");
        assert_eq!(codes(&checked), vec!["TYPL-212"]);
    }

    #[test]
    fn typl_212_error_on_an_enumset() {
        for declaration in [
            "error enumset Flags : Warning",
            "error enumset Flags { LOW = 0 }",
            "error open enumset Flags { LOW = 0 }",
        ] {
            let source = format!("package app\nenum Warning {{ LOW = 0 }}\n{declaration}\n");
            let checked = check_source("app", &source);
            assert_eq!(codes(&checked), vec!["TYPL-212"], "{declaration}");
            let range = checked.diagnostics[0].primary.range;
            assert_eq!(
                &source[usize::from(range.start())..usize::from(range.end())],
                "Flags",
                "{declaration}"
            );
            assert_eq!(
                checked.diagnostics[0].message,
                "`error` is not valid on an `enumset` declaration — only `struct`, `enum`, and `union`",
                "{declaration}"
            );
        }
    }

    #[test]
    fn typl_212_leaves_error_composites_accepted() {
        let checked = check_source(
            "app",
            "package app\n\
             error enum DiagError { FILTER_INVALID = 0 }\n\
             error struct CalFault { detail : Message }\n\
             error union ServiceFault { diag : DiagError  cal : CalFault }\n",
        );
        assert!(codes(&checked).is_empty(), "got: {:?}", checked.diagnostics);
    }

    #[test]
    fn result_union_two_arms_sets_is_result() {
        let checked = check_source(
            "app",
            "package app\n\
             type Speed: km/h [0.0..250.0 step 0.5]\n\
             struct Reading { value : Speed }\n\
             error struct Fault { message : Message }\n\
             union Outcome { ok : Reading, err : Fault }\n",
        );
        assert!(codes(&checked).is_empty(), "got: {:?}", checked.diagnostics);
        let def = union_def(&checked, "Outcome");
        assert!(
            def.is_result,
            "one success + one error arm is a result union"
        );
        assert_eq!(
            def.arms.iter().map(|arm| arm.ordinal).collect::<Vec<_>>(),
            vec![1, 2],
        );
    }

    /// A three-arm mix of error and non-error arms is not the result-union
    /// shape (§10.2).
    #[test]
    fn typl_213_three_arm_mix_is_rejected() {
        let checked = check_source(
            "app",
            "package app\n\
             type Speed: km/h [0.0..250.0 step 0.5]\n\
             struct Reading { value : Speed }\n\
             struct Extra { value : Speed }\n\
             error struct Fault { message : Message }\n\
             union Outcome { ok : Reading, extra : Extra, err : Fault }\n",
        );
        assert_eq!(codes(&checked), vec!["TYPL-213"]);
        assert!(!union_def(&checked, "Outcome").is_result);
    }

    #[test]
    fn typl_214_error_union_with_non_error_arm() {
        let checked = check_source(
            "app",
            "package app\n\
             error enum DiagError { FILTER_INVALID = 0 }\n\
             struct Plain { name : Name }\n\
             error union ServiceFault { diag : DiagError, plain : Plain }\n",
        );
        assert_eq!(codes(&checked), vec!["TYPL-214"]);
    }

    // --- const_value: the shipped interface (task 15 consumes it) ---------

    /// `const_value` follows `const = const` chains to a literal and guards
    /// cycles with a `(package, name)` visited set.
    #[test]
    fn const_value_follows_chains_and_guards_cycles() {
        let mut db = RidlDatabase::default();
        let std = std_package(&mut db);
        let app = package(
            &db,
            "app",
            "package app\nconst BASE = 42\nconst MID = BASE\nconst TOP = MID\nconst LOOP = LOOP\n",
        );
        let ws = Workspace::new(&db, vec![app], BTreeMap::new());
        let resolution = resolve_package(&db, ws, app, std);

        assert_eq!(
            const_value(&db, ws, std, &resolution, "TOP"),
            Some(ConstValue::Number(ExactValue::parse("42").unwrap())),
            "a const->const->const chain resolves to the literal",
        );
        assert_eq!(
            const_value(&db, ws, std, &resolution, "LOOP"),
            None,
            "a self-referential const is cycle-guarded to None",
        );
        assert_eq!(const_value(&db, ws, std, &resolution, "MISSING"), None);
    }

    // --- TYPL-108: §5.7 nominal identity for const inits ------------------

    /// §5.7: a const of a named type is never initialized from a value of
    /// another named type. `Speed` and `Torque` are both float-backed and
    /// nominally distinct — a `Speed` const initialized from a `Torque` const
    /// is TYPL-108.
    #[test]
    fn typl_108_nominal_const_init_from_a_different_named_type() {
        let checked = check_source(
            "app",
            "package app\n\
             type Speed  : km/h [0.0..250.0 step 0.5]\n\
             type Torque : N.m  [0.0..1000.0 step 0.5]\n\
             const MAX_TORQUE : Torque = 1000.0\n\
             const FAST       : Speed  = MAX_TORQUE\n",
        );
        assert_eq!(codes(&checked), vec!["TYPL-108"]);
        assert!(checked.diagnostics[0].message.contains("Speed"));
        assert!(checked.diagnostics[0].message.contains("Torque"));
    }

    const NOMINAL_TYPES: &str = "package app\n\
type Ms    : m/s  [0.0..100.0]\n\
type Speed : km/h [0.0..300.0]\n\
enum Gear { PARK = 0, DRIVE = 1 }\n\
const OTHER : Ms = 10.0\n";

    fn nominal_codes(rest: &str) -> Vec<String> {
        let checked = check_ridl("app", &format!("{NOMINAL_TYPES}{rest}"));
        codes(&checked)
            .iter()
            .map(|code| code.to_string())
            .collect()
    }

    fn assert_nominal_refused(rest: &str, code: &str) {
        let got = nominal_codes(rest);
        let got: Vec<&str> = got
            .iter()
            .map(String::as_str)
            .filter(|code| *code != "TYPL-102")
            .collect();
        assert_eq!(got, vec![code], "{rest}");
    }

    #[test]
    fn a_signal_init_refuses_a_constant_of_another_named_type() {
        assert_nominal_refused(
            "interface I { signal s : Speed = OTHER @[..50ms] }\n",
            "RIDL-110",
        );
    }

    #[test]
    fn a_type_init_refuses_a_constant_of_another_named_type() {
        assert_nominal_refused("type Cruise : km/h [0.0..300.0] = OTHER\n", "TYPL-109");
    }

    #[test]
    fn a_field_init_refuses_a_constant_of_another_named_type() {
        assert_nominal_refused("struct W { s : Speed = OTHER }\n", "TYPL-109");
    }

    #[test]
    fn an_init_refuses_an_untyped_alias_of_another_named_type() {
        assert_nominal_refused(
            "const ALIAS = OTHER\nstruct W { s : Speed = ALIAS }\n",
            "TYPL-109",
        );
    }

    #[test]
    fn an_init_refuses_an_enum_constant_for_a_numeric_type() {
        assert_nominal_refused(
            "const G : Gear = 1\nstruct W { s : Speed = G }\n",
            "TYPL-109",
        );
    }

    #[test]
    fn a_constant_refuses_an_untyped_alias_of_another_named_type() {
        assert_nominal_refused("const ALIAS = OTHER\nconst K : Speed = ALIAS\n", "TYPL-108");
    }

    #[test]
    fn a_constant_refuses_an_enum_constant_for_a_numeric_type() {
        assert_nominal_refused("const G : Gear = 1\nconst K : Speed = G\n", "TYPL-108");
    }

    #[test]
    fn an_enum_constant_refuses_a_constant_of_another_named_type() {
        assert_nominal_refused("const ONE : Ms = 1\nconst K : Gear = ONE\n", "TYPL-108");
    }

    #[test]
    fn an_init_accepts_a_constant_of_the_same_type_or_of_no_named_type() {
        let got = nominal_codes(
            "const SAME : Speed = 1.0\n\
const ALIAS = SAME\n\
const LITERAL = 2.0\n\
const BARE : float = 3.0\n\
const LAUNDERED : float = OTHER\n\
struct W {\n\
  a : Speed = SAME\n\
  b : Speed = ALIAS\n\
  c : Speed = LITERAL\n\
  d : Speed = BARE\n\
  e : Speed = LAUNDERED\n\
}\n\
interface I { signal s : Speed = ALIAS @[..50ms] }\n",
        );
        assert!(got.iter().all(|code| code == "TYPL-102"), "{got:?}");
    }

    const CONSTANT_TYPES: &str = "package app\n\
type Flag : boolean\n\
type Name : string [1..4]\n\
type Blob : bytes [1..4]\n\
type Code : string [1..8 matches /[0-9]+/]\n\
enum Gear { PARK = 0, DRIVE = 5 }\n\
enumset Doors { LEFT = 0 }\n\
struct Pair { flag : Flag }\n\
union Either { a : Flag, b : Name }\n";

    fn constant_codes(consts: &str) -> Vec<String> {
        let checked = check_ridl("app", &format!("{CONSTANT_TYPES}{consts}\n"));
        // TYPL-115 is the note on a type that has no derived init (`Name`).
        codes(&checked)
            .iter()
            .filter(|code| **code != "TYPL-115")
            .map(|code| code.to_string())
            .collect()
    }

    #[test]
    fn a_constant_refuses_a_value_that_does_not_fit_its_declared_type() {
        let mut accepted = Vec::new();
        for consts in [
            "const K : boolean = 1",
            "const K : boolean = \"true\"",
            "const K : boolean = /a+/",
            "const K : integer = true",
            "const K : integer = \"abc\"",
            "const K : integer = 2.5",
            "const K : integer = /a+/",
            "const K : float = false",
            "const K : float = \"abc\"",
            "const K : float = /a+/",
            "const K : string = 5",
            "const K : string = true",
            "const K : bytes = 5",
            "const K : bytes = true",
            "const K : integer = MISSING",
            "const K : integer = K",
            "const T = \"a\"\nconst K : integer = T",
            "const K : Flag = \"true\"",
            "const K : Flag = 1",
            "const K : Name = 5",
            "const K : Name = \"\"",
            "const K : Name = \"abcde\"",
            "const K : Blob = 5",
            "const K : Blob = \"abcde\"",
            "const K : Code = \"ab\"",
            "const T = \"abcde\"\nconst K : Name = T",
            "const K : Name = MISSING",
            "const K : Gear = 1",
            "const K : Gear = 2.5",
            "const K : Gear = \"PARK\"",
            "const K : Gear = PARK",
            "const K : Pair = 1",
            "const K : Either = true",
        ] {
            let got = constant_codes(consts);
            if got != ["TYPL-108"] {
                accepted.push((consts, got));
            }
        }
        assert!(accepted.is_empty(), "{accepted:?}");
    }

    #[test]
    fn a_constant_accepts_a_value_of_its_declared_type() {
        for consts in [
            "const K : boolean = false",
            "const K : integer = 2.0",
            "const K : float = 10",
            "const K : string = \"abc\"",
            "const K : bytes = \"abc\"",
            "const T : Flag = true\nconst K : boolean = T",
            "const K : Flag = true",
            "const K : Name = \"abcd\"",
            "const K : Blob = \"abcd\"",
            "const K : Code = \"12\"",
            "const K : Gear = 5",
            "const K : Gear = 0.0",
            "const T : Gear = 5\nconst K : Gear = T",
        ] {
            let got = constant_codes(consts);
            assert!(got.is_empty(), "{consts}: {got:?}");
        }
    }

    #[test]
    fn an_open_enum_constant_accepts_an_undeclared_value() {
        for consts in [
            "const K : Dtc = 5",
            "const K : Dtc = -1",
            "const T : Dtc = 5\nconst K : Dtc = T",
            "const K : Dtc = 5\ninterface I { command c(x: Dtc) [ require x == K ] @[..50ms] }",
        ] {
            let got = constant_codes(&format!("open enum Dtc {{ AA = 0, BB = 1 }}\n{consts}"));
            assert!(got.is_empty(), "{consts}: {got:?}");
        }
    }

    /// An open enum widens the values, not the kind: a value that fits no
    /// integer is refused, and an init keeps the declared values.
    #[test]
    fn an_open_enum_refuses_a_value_that_is_no_integer_and_an_undeclared_init() {
        for (rest, code) in [
            ("const K : Dtc = 2.5", "TYPL-108"),
            ("const K : Dtc = \"AA\"", "TYPL-108"),
            ("const K : Dtc = 9223372036854775808", "TYPL-108"),
            ("const K : Dtc = 5\nstruct W { d : Dtc = K }", "TYPL-109"),
        ] {
            let got = constant_codes(&format!("open enum Dtc {{ AA = 0, BB = 1 }}\n{rest}"));
            assert_eq!(got, [code], "{rest}");
        }
    }

    /// No reference says which values an enum set constant takes.
    #[test]
    fn an_enum_set_constant_is_not_checked_for_its_value() {
        for consts in [
            "const K : Doors = 0",
            "const K : Doors = 3",
            "const K : Doors = \"a\"",
            "const K : Doors = MISSING",
            "const K : Doors = MISSING\nconst ALIAS = K",
        ] {
            let got = constant_codes(consts);
            assert!(got.is_empty(), "{consts}: {got:?}");
        }
    }

    #[test]
    fn an_enum_set_constant_cannot_negate_a_boolean_reference() {
        let source = format!("{CONSTANT_TYPES}const B = true\nconst K : Doors = -B\n");
        let checked = check_ridl("app", &source);
        assert_eq!(spanned_codes(&checked, &source), [("TYPL-108", "-B")]);
    }

    #[test]
    fn an_unresolved_value_of_another_named_type_is_reported_once() {
        let source = format!("{CONSTANT_TYPES}const P : Doors = MISSING\nconst K : Flag = P\n");
        let checked = check_ridl("app", &source);
        assert_eq!(spanned_codes(&checked, &source), [("TYPL-108", "P")]);
        assert!(
            messages(&checked)
                .iter()
                .any(|message| message.contains("cannot be initialized from `P`"))
        );
    }

    /// No reference says whether a regex constant may declare a type.
    #[test]
    fn a_string_or_bytes_constant_accepts_a_regex_literal() {
        for consts in [
            "const K : string = /a+/",
            "const K : bytes = /a+/",
            "const K : Name = /a+/",
            "const K : Blob = /a+/",
        ] {
            let got = constant_codes(consts);
            assert!(got.is_empty(), "{consts}: {got:?}");
        }
    }

    #[test]
    fn a_bytes_constant_length_is_counted_in_bytes() {
        assert_eq!(constant_codes("const K : Blob = \"ééé\""), ["TYPL-108"]);
        assert!(constant_codes("const K : Name = \"ééé\"").is_empty());
    }

    #[test]
    fn a_constant_of_another_named_type_is_reported_once() {
        assert_eq!(
            constant_codes("const T : Flag = true\nconst K : Gear = T"),
            ["TYPL-108"]
        );
    }

    #[test]
    fn an_init_of_another_named_type_is_reported_once() {
        for rest in [
            "type C : string [1..8] = T",
            "type C : bytes [1..8] = T",
            "struct W { n : Speed = T }",
        ] {
            let checked = check_ridl(
                "app",
                &format!(
                    "package app\ntype Flag : boolean\ntype Speed : integer [0..9]\n\
const T : Flag = true\n{rest}\n"
                ),
            );
            assert_eq!(codes(&checked), ["TYPL-109"], "{rest}");
        }
    }

    /// The named type of a constant is read for a struct, union or enum set
    /// type too.
    #[test]
    fn a_constant_of_a_composite_type_is_a_value_of_another_named_type() {
        for (declared, value, codes) in [("Pair", "1", 2), ("Either", "1", 2), ("Doors", "1", 1)] {
            let source = format!(
                "{CONSTANT_TYPES}type Count : integer [0..9]\n\
const P : {declared} = {value}\nconst K : Count = P\n"
            );
            let checked = check_ridl("app", &source);
            // Without the TYPL-115 notes of `Name`, `Blob` and `Code`.
            let messages: Vec<&str> = messages(&checked)
                .into_iter()
                .filter(|message| !message.contains("no derivable init"))
                .collect();
            assert_eq!(messages.len(), codes, "{declared}: {messages:?}");
            assert!(
                messages
                    .iter()
                    .any(|message| message.contains("cannot be initialized from `P`")),
                "{declared}: {messages:?}"
            );
        }
    }

    #[test]
    fn an_untyped_constant_requires_a_value() {
        for value in ["Flag", "Pair", "I", "NOPE", "K"] {
            let source = format!(
                "{CONSTANT_TYPES}interface I {{ signal s : Flag @10ms }}\nconst K = {value}\n"
            );
            let checked = check_ridl("app", &source);
            assert_eq!(
                spanned_codes(&checked, &source),
                [("TYPL-108", value)],
                "{source}"
            );
            assert_eq!(const_def(&checked, "K").value, value);
        }
        assert_eq!(
            constant_codes("const K = J\nconst J = K"),
            ["TYPL-108", "TYPL-108"]
        );
    }

    #[test]
    fn a_minus_on_a_constant_applies_at_each_reference() {
        let source = "package app\nconst M = 5\nconst N = -5\nconst F = 2.5\n\
                      type Delta : integer [-M..10] = -M\nconst A : Delta = -M\n\
                      const C1 = M\nconst C2 = -C1\nconst C3 = C2\nconst C4 = -C3\n\
                      const D : float = -F\nconst B : integer = -N\nconst E = -A\n\
                      struct S { a : Delta = -M, b : Delta }\n\
                      interface I { signal s : Delta = -M @100ms }\n";
        let checked = check_ridl("app", source);
        assert!(
            spanned_codes(&checked, source).is_empty(),
            "{:?}",
            checked.diagnostics
        );
        for (name, value) in [
            ("A", "-5"),
            ("B", "5"),
            ("C2", "-5"),
            ("C3", "-5"),
            ("C4", "5"),
            ("D", "-2.5"),
            ("E", "5"),
        ] {
            assert_eq!(const_def(&checked, name).value, value, "{name}");
        }
        let delta = type_def(&checked, "Delta");
        assert_eq!(
            delta.constraint.as_ref().unwrap().min.as_deref(),
            Some("-5")
        );
        assert_eq!(delta.declared_init.as_deref(), Some("-5"));
        for field in ["a", "b"] {
            assert_eq!(
                field_init(&checked, "S", field).unwrap().value.as_deref(),
                Some("-5")
            );
        }
        let shape = checked.ir.shapes().next().unwrap();
        let Some(v2::decl::Kind::SignalDef(signal)) = &shape.interface.interactions[0].kind else {
            panic!("expected signal");
        };
        assert_eq!(signal.declared_init.as_deref(), Some("-5"));
    }

    #[test]
    fn a_minus_requires_a_numeric_constant_and_a_valid_result() {
        for (usage, code, at) in [
            ("const K = -B", "TYPL-108", "-B"),
            ("const K : string = -TEXT", "TYPL-108", "-TEXT"),
            ("const K = -R", "TYPL-108", "-R"),
            ("const K = -ALIAS", "TYPL-108", "-ALIAS"),
            ("const K = -Flag", "TYPL-108", "-Flag"),
            ("const K = -NOPE", "TYPL-108", "-NOPE"),
            ("const K : P = -M", "TYPL-108", "-M"),
            ("type T : integer [0..10] = -M", "TYPL-109", "-M"),
            ("struct S { a : P = -M }", "TYPL-109", "-M"),
            ("interface I { signal s : P = -M @10ms }", "RIDL-110", "-M"),
            ("type T : string [-M]", "TYPL-111", "-M"),
            ("type T : integer [-G..10]", "TYPL-105", "-G"),
            ("type T : string [2 matches -R]", "TYPL-226", "-R"),
        ] {
            let source = format!(
                "{CONSTANT_TYPES}type P : integer [0..10]\nconst M = 5\n\
                const B = true\nconst TEXT = \"s\"\nconst R = /a/\nconst G : Gear = DRIVE_NUM\n\
                const DRIVE_NUM = 5\nconst ALIAS = G\n{usage}\n"
            );
            let checked = check_ridl("app", &source);
            assert_eq!(spanned_codes(&checked, &source), [(code, at)], "{usage}");
        }
    }

    #[test]
    fn a_constant_refuses_a_longer_reference_cycle() {
        let got = constant_codes("const A : integer = B\nconst B : integer = A");
        assert_eq!(got, ["TYPL-108", "TYPL-108"]);
    }

    /// A const of a named type initialized from another const of the *same*
    /// named type is fine (nominal identity holds).
    #[test]
    fn same_named_type_const_init_is_clean() {
        let checked = check_source(
            "app",
            "package app\n\
             type Speed : km/h [0.0..250.0 step 0.5]\n\
             const MAX_SPEED : Speed = 250.0\n\
             const CRUISE    : Speed = MAX_SPEED\n",
        );
        assert!(codes(&checked).is_empty(), "got: {:?}", checked.diagnostics);
        // The clean verdict was the whole of this assertion until issue #170,
        // and it is the half that hid the defect: `CRUISE` lowered as the text
        // `"MAX_SPEED"`, which the Rust backend emitted as `Speed(MAX_SPEED)`
        // and rustc rejected. A `const = const` that checks clean must also
        // *lower* to something a backend can emit.
        assert_eq!(const_def(&checked, "CRUISE").value, "250");
    }

    // --- string literal escapes (typl §2.6) --------------------------------

    #[test]
    fn a_string_constant_holds_the_value_of_its_literal() {
        let checked = check_source(
            "app",
            concat!(
                "package app\n",
                r#"const A : string = "say \"hi\"\t\\\uD83D\uDE00\u0000""#,
                "\n",
                "const B : string = A\n",
                r"const R = /a\.\/b/",
                "\n",
            ),
        );
        assert_eq!(codes(&checked), Vec::<&str>::new());
        assert_eq!(const_def(&checked, "A").value, "say \"hi\"\t\\😀\0");
        assert_eq!(const_def(&checked, "B").value, "say \"hi\"\t\\😀\0");
        assert_eq!(const_def(&checked, "R").regex.as_deref(), Some(r"/a\.\/b/"));
    }

    #[test]
    fn a_declared_type_init_and_a_field_init_hold_the_value_of_the_literal() {
        let checked = check_source(
            "app",
            concat!(
                "package app\n",
                r#"const Q : string = "\"""#,
                "\n",
                r#"type Line : string [0..1] = "\n""#,
                "\n",
                "type Mark : string [0..1] = Q\n",
                r#"struct S { line : Line = "\t" }"#,
                "\n",
            ),
        );
        assert_eq!(codes(&checked), Vec::<&str>::new());
        assert_eq!(
            type_def(&checked, "Line").declared_init.as_deref(),
            Some("\n")
        );
        assert_eq!(
            type_def(&checked, "Mark").declared_init.as_deref(),
            Some("\"")
        );
        let Some(v2::struct_member::Member::Field(field)) =
            struct_def(&checked, "S").members[0].member.as_ref()
        else {
            panic!("a field");
        };
        assert_eq!(field.declared_init.as_deref(), Some("\t"));
        assert_eq!(
            field.init.as_ref().and_then(|init| init.value.as_deref()),
            Some("\t")
        );
    }

    #[test]
    fn a_signal_init_holds_the_value_of_the_literal() {
        let checked = check_ridl(
            "app",
            concat!(
                "package app\n",
                "type Line : string [0..3]\n",
                r#"interface I { signal s : Line = "a\nb" @100ms }"#,
                "\n",
            ),
        );
        assert_eq!(codes(&checked), Vec::<&str>::new());
        let shape = checked.ir.shapes().next().expect("one body");
        let Some(v2::decl::Kind::SignalDef(signal)) = shape.interface.interactions[0].kind.as_ref()
        else {
            panic!("a signal");
        };
        assert_eq!(signal.declared_init.as_deref(), Some("a\nb"));
    }

    /// A length is counted over the value: characters for a `string`, UTF-8
    /// bytes for `bytes`. The `matches` clause tests the value as well.
    #[test]
    fn the_init_checks_read_the_value_of_the_literal() {
        let cases = [
            (r#"type T : string [0..8] = "say \"hi\"""#, Vec::new()),
            (r#"type T : string [0..1] = "\uD83D\uDE00""#, Vec::new()),
            (r#"type T : bytes [3] = "\u00e9\n""#, Vec::new()),
            (
                r#"type T : bytes [0..2] = "\u00e9\n""#,
                vec!["init string length 3 exceeds the declared maximum 2"],
            ),
            (
                r#"type T : string [2..4] = "\n""#,
                vec!["init string length 1 is below the declared minimum 2"],
            ),
            (
                r#"type T : string [0..20 matches /[A-Z]+/] = "\u0041""#,
                Vec::new(),
            ),
            (
                r#"type T : string [0..20 matches /.{2}/] = "\n""#,
                vec![r"init string `\n` does not match the type's `matches` pattern /.{2}/"],
            ),
        ];
        for (source, expected) in cases {
            let checked = check_source("app", &format!("package app\n{source}\n"));
            assert_eq!(messages(&checked), expected, "{source}");
        }
    }

    /// The message shows the value on one line: a control character is
    /// written as an escape, and a backslash as two.
    #[test]
    fn a_match_message_holds_no_control_character() {
        let checked = check_source(
            "app",
            concat!(
                "package app\n",
                r#"type T : string [0..20 matches /x/] = "a\u001b[2J\r\n\\b""#,
                "\n",
            ),
        );
        assert_eq!(
            messages(&checked),
            [r"init string `a\u{1b}[2J\r\n\\b` does not match the type's `matches` pattern /x/"]
        );
    }

    /// The parser reports an invalid escape (FORM-102), so the checker adds no
    /// length or `matches` diagnostic for that literal.
    #[test]
    fn a_literal_with_an_invalid_escape_has_no_value_to_check() {
        let checked = check_source("app", "package app\ntype T : string [0..1] = \"\\q\\q\"\n");
        assert_eq!(codes(&checked), Vec::<&str>::new());
    }

    /// The parser reports a raw control character (FORM-102), so the checker
    /// adds no length or `matches` diagnostic for that literal.
    #[test]
    fn a_literal_with_a_raw_control_character_has_no_value_to_check() {
        for source in [
            "package app\ntype T : string [0..1] = \"a\tb\"\n",
            "package app\ntype T : string [0..8, matches /x/] = \"a\tb\"\n",
        ] {
            let checked = check_source("app", source);
            assert_eq!(codes(&checked), Vec::<&str>::new(), "{source:?}");
        }
    }

    /// The reason of a `@deprecated` doc tag is comment text, not a string
    /// literal, so a raw control character in it is kept.
    #[test]
    fn a_deprecated_reason_keeps_a_raw_control_character() {
        let source =
            "package app\n/// @deprecated \"a\tb\"\ntype Speed : km/h [0.0..250.0 step 0.5]\n";
        assert_eq!(
            ridl_syntax::parse(source, Profile::Typl).errors(),
            &[] as &[ridl_syntax::SyntaxError],
        );
        let checked = check_source("app", source);
        assert_eq!(codes(&checked), Vec::<&str>::new());
        assert_eq!(decl(&checked, "Speed").deprecated.as_deref(), Some("a\tb"));
    }

    /// The `ConstDef` named `name`, or a panic naming what is there.
    fn const_def<'a>(checked: &'a CheckedPackage, name: &str) -> &'a v2::ConstDef {
        let Some(v2::decl::Kind::ConstDef(def)) = &decl(checked, name).kind else {
            panic!("`{name}` is not a const def");
        };
        def
    }

    /// **Issue #170.** A constant whose value is a constant reference lowers as
    /// the referenced **value**, in every kind a constant can hold.
    ///
    /// `ConstDef.value` is a bare string with no discriminator, so a reference
    /// left unresolved in it is indistinguishable from a text value spelling
    /// the same name: `const A : string = "B"` and `const A : string = B`
    /// lowered to the identical IR. That is why the repair belongs here and not
    /// in a backend — and why the backends each got it wrong differently, one
    /// emitting uncompilable Rust, one emitting a silently wrong value, one
    /// refusing the package with a message about integer width.
    ///
    /// **Every kind is asserted, not the reported one.** The report named a
    /// named-scalar constant. Bool and text were *silently wrong* rather than
    /// uncompilable, which is worse and would have survived a fix verified by
    /// compiling.
    #[test]
    fn a_constant_reference_lowers_as_the_referenced_value() {
        let checked = check_source(
            "app",
            "package app\n\
             type Tick : integer [0..100]\n\
             const SECRET   : Tick    = 7\n\
             const NAMED    : Tick    = SECRET\n\
             const WHOLE    : integer = 7\n\
             const INT      : integer = WHOLE\n\
             const RATIO    : float   = 3.5\n\
             const FLOAT    : float   = RATIO\n\
             const FLAG     : boolean = true\n\
             const BOOL     : boolean = FLAG\n\
             const GREETING : string  = \"hello\"\n\
             const TEXT     : string  = GREETING\n\
             const VIN_PATTERN = /[A-Z0-9]{17}/\n\
             const ALIAS       = VIN_PATTERN\n\
             const HOP      : integer = INT\n",
        );
        assert!(codes(&checked).is_empty(), "got: {:?}", checked.diagnostics);

        for (name, expected) in [
            ("NAMED", "7"),
            ("INT", "7"),
            ("FLOAT", "3.5"),
            ("BOOL", "true"),
            ("TEXT", "hello"),
            // Two hops: the chain is followed to the literal, not one step.
            ("HOP", "7"),
        ] {
            assert_eq!(
                const_def(&checked, name).value,
                expected,
                "`{name}` must lower as the referenced value, not its name",
            );
            assert_eq!(const_def(&checked, name).regex, None);
        }

        // A reference to a regex constant becomes a regex constant, with the
        // `/…/` delimiters the direct form carries.
        assert_eq!(
            const_def(&checked, "ALIAS").regex.as_deref(),
            Some("/[A-Z0-9]{17}/"),
        );
        assert_eq!(const_def(&checked, "ALIAS").value, "");
    }

    /// A cross-package constant reference resolves in the package that declares
    /// the constant holding it (typl §3.2), so an imported constant lowers as a
    /// value too. A backend sees one package's IR at a time and could not have
    /// resolved this at all, whichever way it tried.
    #[test]
    fn a_cross_package_constant_reference_lowers_as_the_referenced_value() {
        let mut db = RidlDatabase::default();
        let std = std_package(&mut db);
        let common = package(
            &db,
            "veh.common",
            "package veh.common\ntype Speed : km/h [0.0..250.0 step 0.5]\nconst MAX_SPEED : Speed = 250.0\n",
        );
        let cluster = package(
            &db,
            "veh.cluster",
            "package veh.cluster\nimport veh.common.Speed\nimport veh.common.MAX_SPEED\nconst CRUISE : Speed = MAX_SPEED\n",
        );
        let ws = Workspace::new(&db, vec![common, cluster], BTreeMap::new());

        let checked = check_package(&db, ws, cluster, std);
        assert!(codes(&checked).is_empty(), "got: {:?}", checked.diagnostics);
        assert_eq!(const_def(&checked, "CRUISE").value, "250");
    }

    /// A rejected reference keeps the written text in the partial IR.
    #[test]
    fn an_unresolvable_constant_reference_keeps_the_written_text() {
        let cyclic = check_source("app", "package app\nconst LOOP : integer = LOOP\n");
        assert_eq!(
            const_def(&cyclic, "LOOP").value,
            "LOOP",
            "a cycle-guarded reference lowers as the written text, not as a guessed value",
        );

        let unknown = check_source("app", "package app\nconst GHOST : integer = MISSING\n");
        assert_eq!(const_def(&unknown, "GHOST").value, "MISSING");
    }

    /// **Issue #170, the declared-init half.** A constant reference in a
    /// declared init (`= value`, typl §5.8, §6) lowers as the referenced value
    /// for every kind, not only the numeric one.
    ///
    /// The numeric case already resolved, which is exactly what made this hard
    /// to see: `type T : integer [0..100] = SEVEN` was right and
    /// `type T : string [1..20] = GREETING` lowered the *name* as the string
    /// value, so the generated `Default` returned `"GREETING"`. One rule, two
    /// implementations, agreeing on the case anyone would test.
    #[test]
    fn a_constant_reference_in_a_declared_init_lowers_as_the_referenced_value() {
        let checked = check_source(
            "app",
            "package app\n\
             const SEVEN    : integer = 7\n\
             const GREETING : string  = \"hello\"\n\
             const FLAG     : boolean = true\n\
             type Counted : integer [0..100]  = SEVEN\n\
             type Labelled : string [1..20]   = GREETING\n\
             type Enabled : boolean           = FLAG\n\
             struct Holder {\n\
             \x20 count : integer [0..100] = SEVEN\n\
             \x20 label : string [1..20]   = GREETING\n\
             \x20 enabled : boolean        = FLAG\n\
             }\n",
        );
        assert!(codes(&checked).is_empty(), "got: {:?}", checked.diagnostics);

        for (name, expected) in [("Counted", "7"), ("Labelled", "hello"), ("Enabled", "true")] {
            let td = type_def(&checked, name);
            assert_eq!(
                td.declared_init.as_deref(),
                Some(expected),
                "`type {name}`'s declared init must lower as the referenced value",
            );
            assert_eq!(
                td.init.as_ref().and_then(|init| init.value.as_deref()),
                Some(expected),
            );
        }

        let holder = struct_def(&checked, "Holder");
        let fields: Vec<(&str, Option<&str>)> = holder
            .members
            .iter()
            .filter_map(|member| match &member.member {
                Some(v2::struct_member::Member::Field(field)) => {
                    Some((field.name.as_str(), field.declared_init.as_deref()))
                }
                _ => None,
            })
            .collect();
        assert_eq!(
            fields,
            [
                ("count", Some("7")),
                ("label", Some("hello")),
                ("enabled", Some("true")),
            ],
            "a struct field's declared init resolves the same way a type's does",
        );
    }

    #[test]
    fn typl_106_portability_refusals_name_the_construct_and_replacement() {
        for (raw, message) in [
            (
                r"/^a/",
                r"`^` is not accepted: a pattern matches the whole value, so remove the anchor; a literal `^` is `\^`",
            ),
            (
                r"/a$/",
                "`$` is not accepted: a pattern matches the whole value, so remove the anchor; a literal `$` is `[$]`",
            ),
            (
                r"/[a&&b]/",
                "`&&` is not accepted in a class: write one `&`",
            ),
            (
                r"/[a~~b]/",
                "`~~` is not accepted in a class: write one `~`",
            ),
            (r"/[--]/", "`--` is not accepted in a class: write one `-`"),
            (
                r"/a\-b/",
                r"`\-` is accepted inside a class only: write a bare `-`",
            ),
            (
                r"/\p{L}/",
                r"`\p{L}` is not accepted: write explicit ranges, such as `[a-zà-ÿ]`",
            ),
        ] {
            for source in [
                format!("package app\nconst P = {raw}\n"),
                format!("package app\ntype T : string [matches {raw}]\n"),
            ] {
                let checked = check_source("app", &source);
                let errors: Vec<_> = checked
                    .diagnostics
                    .iter()
                    .filter(|d| d.severity == Severity::Error)
                    .collect();
                assert_eq!(errors.len(), 1, "{raw}: {:?}", checked.diagnostics);
                assert_eq!(errors[0].code, DiagCode::TYPL_106, "{raw}");
                assert_eq!(errors[0].message, message, "{raw}");
                let start = source.find(raw).unwrap();
                assert_eq!(usize::from(errors[0].primary.range.start()), start);
                assert_eq!(
                    usize::from(errors[0].primary.range.end()),
                    start + raw.len()
                );
            }
        }
    }

    #[test]
    fn date_init_matches_the_whole_ascii_value() {
        for (value, violations) in [("x2026-11-18", 2), ("٢٠٢٦-١١-١٨", 1), ("2026-11-18", 0)]
        {
            let checked = check_source(
                "app",
                &format!("package app\nstruct Dates {{ d : ridl.std.Date = \"{value}\" }}\n"),
            );
            assert_eq!(
                codes(&checked),
                vec!["TYPL-109"; violations],
                "{value:?}: {:?}",
                checked.diagnostics
            );
        }
    }

    #[test]
    fn init_pattern_refuses_a_prefix_within_the_length_bound() {
        let checked = check_source(
            "app",
            "package app\ntype D : string [0..32 matches /[0-9]{4}-[0-9]{2}-[0-9]{2}/] = \"x2026-11-18\"\n",
        );
        assert_eq!(codes(&checked), vec!["TYPL-109"]);
    }

    #[test]
    fn init_checks_the_second_match_clause_and_names_it() {
        let checked = check_source(
            "app",
            "package app\ntype T : string [0..32 matches /[A-Z]+/ matches /A+/] = \"AB\"\n",
        );
        assert_eq!(codes(&checked), vec!["TYPL-109"]);
        assert_eq!(
            checked.diagnostics[0].message,
            "init string `AB` does not match the type's `matches` pattern /A+/"
        );
    }

    fn string_init_diagnostics(literal: &str, text: &str) -> Vec<Diagnostic> {
        let mut db = RidlDatabase::default();
        let std = std_package(&mut db);
        let pkg = package(&db, "app", "package app\n");
        let ws = Workspace::new(&db, vec![pkg], BTreeMap::new());
        let mut checker = Checker {
            db: &db,
            ws,
            std,
            pkg,
            package_name: "app".into(),
            resolution: resolve_package(&db, ws, pkg, std),
            file_ids: vec![FileId::DETACHED],
            current_file: 0,
            diagnostics: vec![],
            default_timing: timing::builtin_default_timing(),
            default_command_timing: timing::builtin_command_timing(),
            default_query_timing: timing::builtin_query_timing(),
            interface_signals: vec![],
            interface_name: String::new(),
            interface_internal: false,
            shape_lock_prefix: String::new(),
            nested_sites: Vec::new(),
            contract_vocabulary: None,
        };
        let mut parts = ScalarParts::empty();
        parts.constraint = Some(v2::Constraint {
            matches: vec![v2::Match {
                pattern: Some(literal.into()),
                pattern_const: None,
            }],
            ..Default::default()
        });
        checker.check_string_init(
            text,
            &parts,
            false,
            TextRange::new(0.into(), 1.into()),
            DiagCode::TYPL_109,
            "init",
        );
        checker.diagnostics
    }

    #[test]
    fn dot_init_refuses_carriage_return() {
        let diagnostics = string_init_diagnostics("/./", "\r");
        assert_eq!(diagnostics.len(), 1, "{diagnostics:?}");
        assert_eq!(diagnostics[0].code, DiagCode::TYPL_109);
    }

    #[test]
    fn date_init_refuses_a_final_line_feed() {
        let diagnostics = string_init_diagnostics("/[0-9]{4}-[0-9]{2}-[0-9]{2}/", "2026-11-18\n");
        assert_eq!(diagnostics.len(), 1, "{diagnostics:?}");
        assert_eq!(diagnostics[0].code, DiagCode::TYPL_109);
    }

    // --- TYPL-106: I-Regexp validation -----------------------------

    #[test]
    fn typl_106_invalid_regex_constant() {
        let checked = check_source("app", "package app\nconst BAD = /[/\n");
        assert_eq!(codes(&checked), vec!["TYPL-106"]);
        assert_eq!(
            checked.diagnostics[0].message,
            "invalid regular expression syntax: unclosed class"
        );
    }

    #[test]
    fn typl_106_invalid_inline_match_regex() {
        let checked = check_source(
            "app",
            "package app\ntype Bad : string [1..10 matches /[/]\n",
        );
        // The invalid inline regex is TYPL-106; the `matches`-typed `Bad` also has
        // no derivable init and no declared `= value`, so it is TYPL-115 (info).
        assert_eq!(codes(&checked), vec!["TYPL-106", "TYPL-115"]);
        assert_eq!(
            checked.diagnostics[0].message,
            "invalid regular expression syntax: unclosed class"
        );
    }

    /// A valid regex constant reused in a `matches` bound raises no TYPL-106 — the
    /// constant is validated at its declaration, not re-validated at the use
    /// site. A `matches`-typed type is not init-derivable, so `Vin` is TYPL-115
    /// (info) rather than clean.
    #[test]
    fn valid_regex_constant_and_match_are_info_only() {
        let checked = check_source(
            "app",
            "package app\nconst VIN = /[A-HJ-NPR-Z0-9]{17}/\ntype Vin : string [17 matches VIN]\n",
        );
        assert_eq!(codes(&checked), vec!["TYPL-115"]);
        assert_eq!(checked.diagnostics[0].severity, Severity::Info);
        assert_eq!(
            type_def(&checked, "Vin").init,
            Some(v2::InitValue {
                derivable: false,
                value: None,
            }),
        );
    }

    // --- TYPL-220: a pattern the Rust `regex` crate cannot compile --------

    /// Accepted syntax that exceeds the Rust compiler's size limit.
    const REFUSED_BY_THE_REGEX_CRATE: &[&str] =
        &[r"/(a{1000}){1000}/", r"/(([a-z]{1,64}){1,64}){1,64}/"];

    /// Constructs outside I-Regexp, refused before the Rust compiler runs.
    const REFUSED_BY_THE_RECOGNISER: &[&str] = &[
        r"/(?=a)a/",
        r"/(?!a)b/",
        r"/(?<=a)b/",
        r"/(?<!a)b/",
        r"/(a)\1/",
        r"/(?<w>a)\k<w>/",
        r"/\cJ/",
        r"/\0/",
        r"/a[]/",
        r"/[^]/",
        r"/a{,3}/",
        r"/\w{1,256}/",
        r"/[\b]/",
        r"/[\d-z]/",
        r"/[\w-.]/",
        r"/[[]/",
        r"/{/",
        r"/a{/",
        r"/\e/",
        r"/\Q/",
        r"/\k/",
    ];

    #[test]
    fn typl_106_refuses_non_iregexp_inline_and_constant_patterns() {
        for raw in REFUSED_BY_THE_RECOGNISER {
            for source in [
                format!("package app\nconst P = {raw}\n"),
                format!("package app\ntype T : string [1..10 matches {raw}]\n"),
            ] {
                let checked = check_source("app", &source);
                let errors: Vec<_> = checked
                    .diagnostics
                    .iter()
                    .filter(|d| d.severity == Severity::Error)
                    .collect();
                assert_eq!(errors.len(), 1, "{raw}: {:?}", checked.diagnostics);
                assert_eq!(errors[0].code, DiagCode::TYPL_106, "{raw}");
                let start = source.find(raw).unwrap();
                assert_eq!(usize::from(errors[0].primary.range.start()), start);
                assert_eq!(
                    usize::from(errors[0].primary.range.end()),
                    start + raw.len()
                );
            }
        }
    }

    #[test]
    #[allow(deprecated)]
    fn delimiter_escapes_are_decoded_before_recognition_and_kept_in_legacy_ir() {
        for (prefix, clause) in [("", r"/a\/b/"), ("const P = /a\\/b/\n", "P")] {
            let checked = check_source(
                "app",
                &format!("package app\n{prefix}type T : string [0..8 matches {clause}]\n"),
            );
            assert_eq!(
                codes(&checked),
                vec!["TYPL-115"],
                "{:?}",
                checked.diagnostics
            );
            let Some(v2::decl::Kind::TypeDef(td)) = &checked.ir.decls.last().unwrap().kind else {
                panic!("string type")
            };
            let literal = td.constraint.as_ref().unwrap().pattern.as_deref().unwrap();
            assert_eq!(literal, r"/^(?:a\/b)$/");
            let parsed = ridl_syntax::parse(
                &format!("package app\nconst LEGACY = {literal}\n"),
                Profile::Typl,
            );
            assert!(parsed.errors().is_empty(), "{:?}", parsed.errors());
        }
    }

    /// Patterns both engines accept: an ordinary one, and every `matches` pattern
    /// in `ridl.std`, which must keep drawing nothing.
    fn accepted_by_both_engines() -> Vec<String> {
        let std_patterns = ridl_core::std_lib::RIDL_STD_SOURCE
            .lines()
            .filter_map(|line| {
                let start = line.find("matches /")? + "matches ".len();
                let end = line.rfind("/]")? + 1;
                Some(line[start..end].to_string())
            })
            .collect::<Vec<_>>();
        assert!(
            std_patterns.len() >= 5,
            "ridl.std's `matches` patterns were not found: {std_patterns:?}"
        );
        std::iter::once(r"/[A-Z]{2}/".to_string())
            .chain(std_patterns)
            .collect()
    }

    /// Every `matches` pattern in the codegen model the backends read, as the
    /// backend receives it (delimiters already stripped by the lowering).
    fn backend_patterns(checked: &CheckedPackage) -> Vec<String> {
        use ridl_ir::codegen::v1;
        ridl_ir::codegen::lower(&checked.ir, &[])
            .declarations
            .iter()
            .filter_map(|declaration| match declaration.kind.as_ref() {
                Some(v1::declaration::Kind::Scalar(scalar)) => scalar.constraint.as_ref(),
                _ => None,
            })
            .flat_map(|c| ridl_ir::pattern::model_match_clauses(c).clauses)
            .filter_map(|clause| clause.pattern.map(str::to_owned))
            .collect()
    }

    /// The probes pass recognition but their engine texts exceed Rust's limits.
    #[test]
    fn typl_220_probes_pass_the_recogniser_but_not_the_regex_crate() {
        for raw in REFUSED_BY_THE_REGEX_CRATE {
            assert_eq!(
                crate::pattern::check(&ridl_ir::pattern::pattern_text(raw)),
                Ok(())
            );
            let engine =
                ridl_ir::pattern::rust_engine_text(&ridl_ir::pattern::normalised_pattern(raw));
            assert!(
                regex::Regex::new(&engine).is_err(),
                "{raw}: regex accepts it"
            );
        }
    }

    /// Normalising a dot can exceed Rust's size limit even when the raw dot fits.
    #[test]
    fn typl_220_compiles_the_normalised_engine_text() {
        let literal = "/.{10300}/";
        let normalised =
            ridl_ir::pattern::rust_engine_text(&ridl_ir::pattern::normalised_pattern(literal));
        let raw = ridl_ir::pattern::rust_engine_text(&ridl_ir::pattern::pattern_text(literal));
        assert!(
            regex::Regex::new(&raw).is_ok(),
            "raw dot fits the size limit"
        );
        assert!(matches!(
            regex::Regex::new(&normalised),
            Err(regex::Error::CompiledTooBig(_))
        ));
        let checked = check_source(
            "app",
            &format!("package app\ntype T : string [1..11000 matches {literal}]\n"),
        );
        assert_eq!(codes(&checked), vec!["TYPL-220", "TYPL-115"]);
        assert!(checked.diagnostics[0].message.contains("size limit"));
    }

    /// An inline `matches` pattern the `regex` crate cannot compile is TYPL-220,
    /// on the pattern literal. The `matches`-typed type is TYPL-115 (info) as
    /// for any pattern.
    #[test]
    fn typl_220_refuses_an_inline_match_pattern_the_regex_crate_cannot_compile() {
        for raw in REFUSED_BY_THE_REGEX_CRATE {
            let source = format!("package app\ntype T : string [1..10 matches {raw}]\n");
            let checked = check_source("app", &source);
            assert_eq!(
                codes(&checked),
                vec!["TYPL-220", "TYPL-115"],
                "{raw}: got: {:?}",
                checked.diagnostics
            );
            let start = source.find(raw).expect("the pattern is in the source");
            let range = checked.diagnostics[0].primary.range;
            assert_eq!(usize::from(range.start()), start, "{raw}");
            assert_eq!(usize::from(range.end()), start + raw.len(), "{raw}");
            // The message gives the crate's reason on one line.
            let message = &checked.diagnostics[0].message;
            assert!(
                message.starts_with("the Rust `regex` crate cannot compile this pattern: ")
                    && !message.contains('\n'),
                "{raw}: {message}"
            );
        }
    }

    /// A `matches` clause that cannot apply draws TYPL-226 at the clause: on
    /// `bytes`, naming a constant that is not a regex, and naming no constant.
    #[test]
    fn typl_226_reports_a_match_clause_that_cannot_apply() {
        for (decl, clause, message) in [
            (
                "type T : bytes [4 matches /a/]",
                "/a/",
                "`bytes` takes no `matches` clause; it is opaque",
            ),
            (
                "const N : int = 3\ntype T : string [8 matches N]",
                "N",
                "`matches N` does not name a regex constant; no pattern would be checked",
            ),
            (
                "type T : string [8 matches MISSING]",
                "MISSING",
                "`matches MISSING` does not name a regex constant; no pattern would be checked",
            ),
            (
                "struct S { s : string [8 matches MISSING] }",
                "MISSING",
                "`matches MISSING` does not name a regex constant; no pattern would be checked",
            ),
            (
                "struct S { b : bytes [4 matches /a/] }",
                "/a/",
                "`bytes` takes no `matches` clause; it is opaque",
            ),
        ] {
            let source = format!("package app\n{decl}\n");
            let checked = check_source("app", &source);
            let found: Vec<_> = checked
                .diagnostics
                .iter()
                .filter(|d| d.code.as_str() == "TYPL-226")
                .collect();
            assert_eq!(found.len(), 1, "{decl}: got: {:?}", checked.diagnostics);
            assert_eq!(found[0].message, message, "{decl}");
            let start = source.rfind(clause).expect("the clause is in the source");
            let range = found[0].primary.range;
            assert_eq!(usize::from(range.start()), start, "{decl}");
            assert_eq!(usize::from(range.end()), start + clause.len(), "{decl}");
        }
    }

    /// An inline regex and a regex constant in `matches` still check clean.
    #[test]
    fn typl_226_accepts_an_inline_regex_and_a_regex_constant() {
        for decl in [
            "type T : string [8 matches /a/]",
            "const R = /a/\ntype T : string [8 matches R]",
            "const R = /a/\nconst Q = R\ntype T : string [8 matches Q]",
            "const R = /a/\nstruct S { s : string [8 matches R] }",
        ] {
            let source = format!("package app\n{decl}\n");
            let checked = check_source("app", &source);
            assert!(
                !checked
                    .diagnostics
                    .iter()
                    .any(|d| d.severity == Severity::Error),
                "{decl}: got: {:?}",
                checked.diagnostics
            );
        }
    }

    /// A qualified name in `matches` draws its parse error only, not TYPL-226.
    #[test]
    fn typl_226_is_not_reported_after_a_qualified_match_name() {
        let checked = check_source(
            "app",
            "package app\nconst R = /a/\ntype T : string [8 matches lib.R]\n",
        );
        // `check_source` reports checker diagnostics only; FORM-101 comes
        // from the parser.
        let codes = codes(&checked);
        assert!(!codes.contains(&"TYPL-226"), "got: {codes:?}");
    }

    /// A regex constant imported from another package applies in `matches`.
    #[test]
    fn typl_226_accepts_an_imported_regex_constant() {
        let mut db = RidlDatabase::default();
        let std = std_package(&mut db);
        let common = package(&db, "common", "package common\nconst R = /a/\n");
        let app = package(
            &db,
            "app",
            "package app\nimport common.R\ntype T : string [8 matches R]\n",
        );
        let workspace = Workspace::new(&db, vec![common, app], BTreeMap::new());
        let checked = check_package(&db, workspace, app, std);
        assert!(
            !checked
                .diagnostics
                .iter()
                .any(|d| d.severity == Severity::Error),
            "got: {:?}",
            checked.diagnostics
        );
    }

    /// A nested counted repetition reports the compiled-size limit and cause.
    #[test]
    fn typl_220_size_limit_message_names_nested_counted_repetitions() {
        let checked = check_source(
            "app",
            "package app\ntype Word : string [1..256 matches /(([a-z]{1,64}){1,64}){1,64}/]\n",
        );
        assert_eq!(codes(&checked), vec!["TYPL-220", "TYPL-115"]);
        assert_eq!(
            checked.diagnostics[0].message,
            "the Rust `regex` crate cannot compile this pattern: the compiled pattern exceeds \
             the crate's size limit of 10485760 bytes; a counted repetition inside another \
             counted repetition is the usual cause (typl §2.7)"
        );
    }

    /// The `regex` crate's verdict on a pattern is kept across checks, keyed
    /// on the pattern text, so the language server's repeated `check_package`
    /// runs do not compile a Unicode pattern again on every edit (issue
    /// #603). A verdict already recorded is answered without asking the crate,
    /// which is what `validate_regex` reads, a new verdict is recorded under
    /// the pattern text, and the record is emptied when it reaches its bound,
    /// so it cannot grow without limit.
    #[test]
    fn typl_220_keeps_the_regex_crate_verdict_across_checks() {
        // A pattern no other test compiles, recorded with a verdict the crate
        // would not give: the check reports the recorded verdict.
        let seeded = &ridl_ir::pattern::rust_engine_text("seeded-for-issue-603");
        REGEX_CRATE_VERDICTS
            .lock()
            .unwrap()
            .insert(seeded.to_string(), Some("seeded verdict".to_string()));
        assert_eq!(
            regex_crate_verdict(seeded),
            Some("seeded verdict".to_string())
        );
        let checked = check_source(
            "app",
            "package app\ntype T : string [1..32 matches /seeded-for-issue-603/]\n",
        );
        assert_eq!(
            codes(&checked),
            vec!["TYPL-220", "TYPL-115"],
            "got: {:?}",
            checked.diagnostics
        );
        assert!(
            checked.diagnostics[0].message.contains("seeded verdict"),
            "{}",
            checked.diagnostics[0].message
        );

        // A verdict the crate gives is recorded under the pattern text.
        let compiled = "^[a-z]{603}$";
        let refused = "^(?=a)a{603}$";
        assert_eq!(regex_crate_verdict(compiled), None);
        assert!(regex_crate_verdict(refused).is_some());
        {
            let verdicts = REGEX_CRATE_VERDICTS.lock().unwrap();
            assert_eq!(verdicts.get(compiled), Some(&None));
            assert!(matches!(verdicts.get(refused), Some(Some(_))));
        }

        // The record is emptied, not trimmed, once it holds the bound: with
        // the bound filled, the next verdict recorded is the only one left.
        // Another test may record a verdict in the meantime, which only
        // makes the record fuller.
        {
            let mut verdicts = REGEX_CRATE_VERDICTS.lock().unwrap();
            verdicts.clear();
            for n in 0..REGEX_CRATE_VERDICTS_BOUND {
                verdicts.insert(format!("^filler-603-{n}$"), None);
            }
        }
        let newest = "^newest-for-issue-603$";
        assert_eq!(regex_crate_verdict(newest), None);
        let verdicts = REGEX_CRATE_VERDICTS.lock().unwrap();
        assert_eq!(verdicts.get(newest), Some(&None));
        let fillers = verdicts
            .keys()
            .filter(|key| key.starts_with("^filler-603-"))
            .count();
        assert_eq!(fillers, 0, "{} verdicts recorded", verdicts.len());
    }

    /// Two threads that miss the same pattern in a record one entry short of
    /// its bound and compile it at once leave every other entry in place
    /// (issue #648): the first records the pattern and fills the record, and
    /// the second finds the entry already present, so it empties nothing,
    /// keeps the first verdict and returns it. The compile step waits until
    /// both threads have missed, so the race happens on every run; the wait
    /// has a deadline, so a compile run under the lock fails the test instead
    /// of hanging it. The record is the test's own, because other tests use
    /// the process-wide one at the same time.
    #[test]
    fn a_duplicate_regex_verdict_does_not_empty_a_record_one_short_of_its_bound() {
        let verdicts: Mutex<HashMap<String, Option<String>>> = Mutex::new(
            (1..REGEX_CRATE_VERDICTS_BOUND)
                .map(|n| (format!("^filler-648-{n}$"), None))
                .collect(),
        );
        let pattern = "^duplicate-for-issue-648$";
        let missed = std::sync::atomic::AtomicUsize::new(0);
        let compiled = std::sync::atomic::AtomicUsize::new(0);
        let both_missed = || {
            missed.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
            let deadline = std::time::Instant::now() + std::time::Duration::from_secs(10);
            while missed.load(std::sync::atomic::Ordering::SeqCst) < 2 {
                assert!(
                    std::time::Instant::now() < deadline,
                    "the other thread never reached the compile step"
                );
                std::thread::sleep(std::time::Duration::from_millis(1));
            }
        };
        let returned: Vec<Option<String>> = std::thread::scope(|scope| {
            let threads: Vec<_> = (0..2)
                .map(|_| {
                    scope.spawn(|| {
                        recorded_verdict(&verdicts, pattern, |_| {
                            both_missed();
                            let n = compiled.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
                            Some(format!("verdict {n}"))
                        })
                    })
                })
                .collect();
            threads
                .into_iter()
                .map(|thread| thread.join().expect("the thread finishes"))
                .collect()
        });

        assert_eq!(
            compiled.into_inner(),
            2,
            "both threads compiled the pattern"
        );

        let verdicts = verdicts.into_inner().unwrap();
        assert_eq!(verdicts.len(), REGEX_CRATE_VERDICTS_BOUND);
        let fillers = verdicts
            .keys()
            .filter(|key| key.starts_with("^filler-648-"))
            .count();
        assert_eq!(fillers, REGEX_CRATE_VERDICTS_BOUND - 1);
        let kept = verdicts.get(pattern).cloned().flatten();
        assert!(kept.is_some(), "the record keeps a verdict for the pattern");
        assert!(
            returned.iter().all(|verdict| *verdict == kept),
            "both threads return the recorded verdict {kept:?}: {returned:?}"
        );
    }

    /// The checker compiles a pattern with the same `regex` configuration the
    /// Rust backend emits: `regex::Regex::new`, whose default builder options
    /// are Unicode mode on. Under `RegexBuilder::unicode(false)` in the checker
    /// alone, a non-ASCII range and a `.` that may match a non-ASCII character do not
    /// compile, so these would draw TYPL-220 while the generated code compiles
    /// them.
    #[test]
    fn typl_220_uses_the_regex_configuration_the_rust_backend_emits() {
        for raw in [r"/[à-ÿ]+/", r"/.+/"] {
            let checked = check_source(
                "app",
                &format!("package app\ntype T : string [1..32 matches {raw}]\n"),
            );
            assert_eq!(
                codes(&checked),
                vec!["TYPL-115"],
                "{raw}: got: {:?}",
                checked.diagnostics
            );
        }
    }

    /// A regex constant the `regex` crate cannot compile is TYPL-220 at the
    /// constant's declaration, and only there: the `matches` that reuses it is
    /// not reported a second time, as for TYPL-106.
    #[test]
    fn typl_220_refuses_a_regex_constant_the_regex_crate_cannot_compile() {
        for raw in REFUSED_BY_THE_REGEX_CRATE {
            let source =
                format!("package app\nconst P = {raw}\ntype T : string [1..10 matches P]\n");
            let checked = check_source("app", &source);
            assert_eq!(
                codes(&checked),
                vec!["TYPL-220", "TYPL-115"],
                "{raw}: got: {:?}",
                checked.diagnostics
            );
            let start = source.find(raw).expect("the pattern is in the source");
            let range = checked.diagnostics[0].primary.range;
            assert_eq!(usize::from(range.start()), start, "{raw}");
        }
    }

    /// A pattern outside I-Regexp is TYPL-106 alone; TYPL-220 is only for
    /// accepted syntax, so the two never stack.
    #[test]
    fn typl_220_is_not_added_to_typl_106() {
        let checked = check_source("app", "package app\nconst BAD = /(/\n");
        assert_eq!(codes(&checked), vec!["TYPL-106"]);
    }

    /// An ordinary pattern and every `ridl.std` pattern draw nothing but the
    /// TYPL-115 information that any `matches`-typed type draws.
    #[test]
    fn typl_220_accepts_the_patterns_both_engines_accept() {
        for raw in accepted_by_both_engines() {
            let inline = check_source(
                "app",
                &format!("package app\ntype T : string [1..32 matches {raw}]\n"),
            );
            assert_eq!(
                codes(&inline),
                vec!["TYPL-115"],
                "{raw}: got: {:?}",
                inline.diagnostics
            );
            let named = check_source("app", &format!("package app\nconst P = {raw}\n"));
            assert!(
                codes(&named).is_empty(),
                "{raw}: got: {:?}",
                named.diagnostics
            );
        }
    }

    /// The end-to-end claim TYPL-220 exists for (driftsys/ridl#437): every
    /// `matches` pattern that passes the checker reaches the backend as text the
    /// real `regex` crate compiles, so the generated `Regex::new(..).expect(..)`
    /// cannot panic on it. Each candidate is written inline and through a
    /// regex constant, and the pattern is read from the codegen model the
    /// Rust backend reads, not from the source.
    #[test]
    fn every_pattern_the_checker_passes_compiles_under_the_regex_crate() {
        let candidates = REFUSED_BY_THE_REGEX_CRATE
            .iter()
            .map(|raw| raw.to_string())
            .chain(accepted_by_both_engines())
            .chain([r"/(/".to_string()]);
        let mut compiled = 0;
        for raw in candidates {
            for source in [
                format!("package app\ntype T : string [1..32 matches {raw}]\n"),
                format!("package app\nconst P = {raw}\ntype T : string [1..32 matches P]\n"),
            ] {
                let checked = check_source("app", &source);
                if checked
                    .diagnostics
                    .iter()
                    .any(|diagnostic| diagnostic.severity == Severity::Error)
                {
                    continue;
                }
                let patterns = backend_patterns(&checked);
                assert_eq!(patterns.len(), 1, "{source}: {patterns:?}");
                for pattern in patterns {
                    assert!(
                        regex::Regex::new(&ridl_ir::pattern::rust_engine_text(&pattern)).is_ok(),
                        "{source}: the checker passed `{pattern}`, which `regex` cannot compile"
                    );
                    compiled += 1;
                }
            }
        }
        // Not vacuous: every accepted pattern, in both forms, reached the check.
        assert_eq!(compiled, 2 * accepted_by_both_engines().len());
    }

    // --- TYPL-005: internal-type exposure ---------------------------------

    #[test]
    fn typl_005_public_struct_exposes_internal_field_type() {
        let checked = check_source(
            "app",
            "package app\ninternal type Secret : integer [0..10]\nstruct Public { s : Secret }\n",
        );
        assert_eq!(codes(&checked), vec!["TYPL-005"]);
        assert!(checked.diagnostics[0].message.contains("Secret"));
    }

    /// An `internal` declaration may reference an `internal` type freely — the
    /// contract surface is not widened.
    #[test]
    fn internal_declaration_may_reference_an_internal_type() {
        let checked = check_source(
            "app",
            "package app\ninternal type Secret : integer [0..10]\ninternal struct Helper { s : Secret }\n",
        );
        assert!(codes(&checked).is_empty(), "got: {:?}", checked.diagnostics);
    }

    /// A public type exposing an `internal` constant in a range bound is
    /// TYPL-005 (§3.3 "bounds constants").
    #[test]
    fn typl_005_public_type_exposes_internal_bound_constant() {
        let checked = check_source(
            "app",
            "package app\ninternal const SECRET_MAX = 100\ntype Level : integer [0..SECRET_MAX]\n",
        );
        assert_eq!(codes(&checked), vec!["TYPL-005"]);
        assert!(checked.diagnostics[0].message.contains("SECRET_MAX"));
    }

    // --- TYPL-005 and RIDL-143 on the interaction layer (issue #161) -------
    //
    // The exposure rule used to be a step of the typl definition lowering, so
    // the two declaration kinds of the interaction layer — `interface` and
    // `service` — were never checked: a public interface over an `internal`
    // payload compiled with zero diagnostics and then failed a consumer's
    // `-D warnings` build, and a public service could publish an `internal`
    // interface. Each test below pairs the refusal with the legal case it must
    // leave alone; the rule is about a *public* item naming a package-private
    // one, and rejecting `internal` over `internal` would be the worse failure.

    /// Every ridl type position is an exposure position. The fixture names one
    /// `internal` type from each of them at once — a signal, event and fixed
    /// payload, an array element, a command and query parameter, a stream
    /// element in both positions, a query return, a tuple-return field, and
    /// both arms of an inline `T | E` — so that a position quietly dropping out
    /// of the walk changes the count.
    #[test]
    fn typl_005_covers_every_interaction_type_position() {
        let checked = check_ridl(
            "app",
            "package app\n\
             type Tick : integer [0..100]\n\
             error struct Bang { code : Tick }\n\
             internal type Hidden : integer [0..10]\n\
             internal error struct Boom { code : Tick }\n\
             interface Panel {\n\
             \x20 signal a : Hidden @1s\n\
             \x20 event b : Hidden @[1s..2s]\n\
             \x20 fixed c : Hidden\n\
             \x20 fixed d : [Hidden; 1..4]\n\
             \x20 command e(p : Hidden) @[..50ms]\n\
             \x20 command f(p : <Hidden>) @[..50ms]\n\
             \x20 query g() : Hidden @[..50ms]\n\
             \x20 query h() : (x : Hidden, y : Tick) @[..50ms]\n\
             \x20 query i() : <Hidden> @[..50ms]\n\
             \x20 query j() : Tick | Boom @[..50ms]\n\
             \x20 query k() : Hidden | Bang @[..50ms]\n\
             }\n",
        );
        assert_eq!(
            codes(&checked),
            vec!["TYPL-005"; 11],
            "one per exposure position; got: {:?}",
            messages(&checked),
        );
        assert!(
            checked.diagnostics[0].message.contains("public `Panel`")
                && checked.diagnostics[0].message.contains("`Hidden`"),
            "the message names both the exposing declaration and the exposed one: {}",
            checked.diagnostics[0].message,
        );
    }

    /// The legal direction, over the same eleven positions: an `internal`
    /// interface may name `internal` types freely. Both sides generate
    /// package-private code (ADR-0008 decision 7), so nothing is exposed —
    /// reporting here would be the over-rejection failure.
    #[test]
    fn internal_interface_may_name_internal_types_in_every_position() {
        let checked = check_ridl(
            "app",
            "package app\n\
             type Tick : integer [0..100]\n\
             error struct Bang { code : Tick }\n\
             internal type Hidden : integer [0..10]\n\
             internal error struct Boom { code : Tick }\n\
             internal const MAXLEN = 4\n\
             internal enum Mode { OFF = 0, ON = 1 }\n\
             internal interface Panel {\n\
             \x20 signal a : Hidden @1s\n\
             \x20 event b : Hidden @[1s..2s]\n\
             \x20 fixed c : Hidden\n\
             \x20 fixed d : [Hidden; 1..MAXLEN]\n\
             \x20 command e(p : Hidden) @[..50ms]\n\
             \x20 command f(p : <Hidden>) @[..50ms]\n\
             \x20 query g() : Hidden @[..50ms]\n\
             \x20 query h() : (x : Hidden, y : Tick) @[..50ms]\n\
             \x20 query i() : <Hidden> @[..50ms]\n\
             \x20 query j() : Tick | Boom @[..50ms]\n\
             \x20 query k() : Hidden | Bang @[..50ms]\n\
             \x20 command l(p : Tick) [ require p < MAXLEN ] @[..50ms]\n\
             \x20 query m(p : Tick) : Mode [ ensure result == Mode.ON ] @[..50ms]\n\
             }\n",
        );
        assert!(codes(&checked).is_empty(), "got: {:?}", messages(&checked),);
    }

    /// A public interface over public types is clean even when the package
    /// holds `internal` declarations: the rule reads the referenced symbol's
    /// visibility, not the package's.
    #[test]
    fn public_interface_over_public_types_is_clean() {
        let checked = check_ridl(
            "app",
            "package app\n\
             type Tick : integer [0..100]\n\
             internal type Hidden : integer [0..10]\n\
             interface Panel {\n\
             \x20 signal a : Tick @1s\n\
             \x20 query g() : Tick @[..50ms]\n\
             }\n",
        );
        assert!(codes(&checked).is_empty(), "got: {:?}", messages(&checked),);
    }

    /// A service's inline shape is an interface shape (ridl §14.5), and the
    /// service that holds it is always public — so its interaction types are
    /// exposure positions too. The named-interface half is covered by the
    /// interface tests above; this is the store a consumer walking
    /// `Package.interfaces` alone never sees.
    #[test]
    fn typl_005_reaches_a_service_inline_shape() {
        let checked = check_ridl(
            "app",
            "package app\n\
             internal type Hidden : integer [0..10]\n\
             service Panel {\n\
             \x20 signal a : Hidden @1s\n\
             \x20 command e(p : Hidden) @[..50ms]\n\
             }\n",
        );
        assert_eq!(codes(&checked), vec!["TYPL-005", "TYPL-005"]);
        assert!(
            checked.diagnostics[0].message.contains("`Panel`"),
            "the message names the service: {}",
            checked.diagnostics[0].message,
        );
    }

    /// RIDL-143: a public service publishing an `internal` interface. It is not
    /// TYPL-005 because what leaks is an interface rather than a type, and
    /// because a service takes no `internal` modifier — so TYPL-005's other
    /// remedy, marking the exposing declaration internal too, does not exist.
    #[test]
    fn ridl_143_service_publishes_an_internal_interface() {
        let checked = check_ridl(
            "app",
            "package app\n\
             type Tick : integer [0..100]\n\
             internal interface Hidden {\n\
             \x20 signal a : Tick @1s\n\
             }\n\
             service Panel : Hidden\n",
        );
        assert_eq!(codes(&checked), vec!["RIDL-143"]);
        let message = &checked.diagnostics[0].message;
        assert!(
            message.contains("`Panel`") && message.contains("`Hidden`"),
            "the message names the service and the shape: {message}",
        );
        assert!(
            message.contains("inline shape"),
            "the message says what is allowed, not only what is refused: {message}",
        );
    }

    /// The legal counterpart: a service publishing a public interface. The
    /// shape's own payload types are public too, so nothing is exposed.
    #[test]
    fn service_publishing_a_public_interface_is_clean() {
        let checked = check_ridl(
            "app",
            "package app\n\
             type Tick : integer [0..100]\n\
             interface Shown {\n\
             \x20 signal a : Tick @1s\n\
             }\n\
             service Panel : Shown\n",
        );
        assert!(codes(&checked).is_empty(), "got: {:?}", messages(&checked),);
    }

    /// A `require`/`ensure` clause is published verbatim: IR v2 carries its
    /// canonical source text (ADR-0008 decision 14) and both backends emit that
    /// text as data, so an `internal` constant or enum type named by one is an
    /// exposure exactly as a payload type is.
    #[test]
    fn typl_005_covers_a_contract_reference() {
        let checked = check_ridl(
            "app",
            "package app\n\
             type Tick : integer [0..100]\n\
             internal const SECRET_MAX = 7\n\
             internal enum Mode { OFF = 0, ON = 1 }\n\
             interface Panel {\n\
             \x20 command e(p : Tick) [ require p < SECRET_MAX ] @[..50ms]\n\
             \x20 query g(p : Tick) : Tick [ ensure result > SECRET_MAX ] @[..50ms]\n\
             \x20 command h(p : Mode) [ require p == Mode.ON ] @[..50ms]\n\
             }\n",
        );
        // Two constant reads, then the parameter type and the enum head of
        // `Mode.ON` — the enum type is named twice, in two positions.
        assert_eq!(
            codes(&checked),
            vec!["TYPL-005"; 4],
            "got: {:?}",
            messages(&checked)
        );
        assert!(
            checked.diagnostics[0]
                .message
                .contains("internal constant `SECRET_MAX`"),
            "got: {}",
            checked.diagnostics[0].message,
        );
    }

    /// A parameter shadows a package constant of the same name — the contract
    /// environment binds parameters before the package vocabulary (expr-core
    /// §6), so the clause does not reference the constant and there is nothing
    /// to expose. Reporting here would reject a correct file.
    #[test]
    fn a_parameter_shadowing_an_internal_constant_is_not_an_exposure() {
        let checked = check_ridl(
            "app",
            "package app\n\
             type Tick : integer [0..100]\n\
             internal const level = 5\n\
             interface Panel {\n\
             \x20 command e(level : Tick) [ require level < 10 ] @[..50ms]\n\
             }\n",
        );
        assert!(codes(&checked).is_empty(), "got: {:?}", messages(&checked),);
    }

    /// The two clause kinds do not bind the same names, and the exposure check
    /// has to follow that rather than assume it. A `require` sees the
    /// interface's own signals (ridl §13), so a signal spelled like an
    /// `internal` constant shadows it and the clause exposes nothing.
    ///
    /// An `ensure` does **not**: [`Checker::lower_contracts`] builds its scope
    /// with `signals: &[]`, so the same spelling resolves to the package
    /// constant and the published clause text names a declaration no importer
    /// can resolve. An earlier version of this check re-derived the binding
    /// order from the enclosing syntax, matched a `SignalDef` under the
    /// interface whatever the clause kind, and accepted the `ensure` case in
    /// silence. Both halves are asserted here so the pair cannot drift again.
    #[test]
    fn an_ensure_binds_no_signals_so_a_shadowing_signal_still_exposes() {
        let require = check_ridl(
            "app",
            "package app\n\
             type Tick : integer [0..100]\n\
             internal const MAX_LEVEL = 5\n\
             interface Panel {\n\
             \x20 signal MAX_LEVEL : Tick @1s\n\
             \x20 command c(p : Tick) [ require p < MAX_LEVEL ] @[..50ms]\n\
             }\n",
        );
        assert!(
            codes(&require).is_empty(),
            "a `require` binds the signal, so nothing is exposed; got: {:?}",
            messages(&require),
        );

        let ensure = check_ridl(
            "app",
            "package app\n\
             type Tick : integer [0..100]\n\
             internal const MAX_LEVEL = 5\n\
             interface Panel {\n\
             \x20 signal MAX_LEVEL : Tick @1s\n\
             \x20 query g(p : Tick) : Tick [ ensure result > MAX_LEVEL ] @[..50ms]\n\
             }\n",
        );
        assert_eq!(
            codes(&ensure),
            vec!["TYPL-005"],
            "an `ensure` binds no signal, so the name is the constant; got: {:?}",
            messages(&ensure),
        );
        assert!(
            ensure.diagnostics[0]
                .message
                .contains("internal constant `MAX_LEVEL`"),
            "got: {}",
            ensure.diagnostics[0].message,
        );
    }

    /// A collection length `Bound` is a bounds constant too (typl §3.3). It is
    /// a structurally distinct node from a scalar `Constraint` — a length bound
    /// is a direct child of the `ArrayType`/`MapType` — so the two had to be
    /// named separately, and only the constraint was, leaving two identical
    /// positions with one flagged and one silent. Both forms are asserted, and
    /// the `internal` counterpart must stay legal.
    #[test]
    fn typl_005_covers_a_collection_length_bound() {
        let typl = check_source(
            "app",
            "package app\n\
             type Tick : integer [0..100]\n\
             internal const MAXLEN = 4\n\
             struct Holder { f : [Tick; 1..MAXLEN] }\n",
        );
        assert_eq!(codes(&typl), vec!["TYPL-005"], "got: {:?}", messages(&typl));

        let ridl = check_ridl(
            "app",
            "package app\n\
             type Tick : integer [0..100]\n\
             internal const MAXLEN = 4\n\
             interface Panel {\n\
             \x20 fixed d : [Tick; 1..MAXLEN]\n\
             }\n",
        );
        assert_eq!(codes(&ridl), vec!["TYPL-005"], "got: {:?}", messages(&ridl));

        let legal = check_ridl(
            "app",
            "package app\n\
             type Tick : integer [0..100]\n\
             internal const MAXLEN = 4\n\
             internal interface Panel {\n\
             \x20 fixed d : [Tick; 1..MAXLEN]\n\
             }\n",
        );
        assert!(codes(&legal).is_empty(), "got: {:?}", messages(&legal));
    }

    /// A signal's `= value` override is not an exposure position, matching the
    /// typl rule the layer below applies: §3.3 names fields, arms, bounds
    /// constants and backing, and deliberately not init values, which resolve
    /// to a literal rather than carrying the constant's name.
    #[test]
    fn a_signal_init_override_is_not_an_exposure_position() {
        let checked = check_ridl(
            "app",
            "package app\n\
             type Tick : integer [0..100]\n\
             internal const SEED = 5\n\
             interface Panel {\n\
             \x20 signal a : Tick = SEED @1s\n\
             }\n",
        );
        assert!(codes(&checked).is_empty(), "got: {:?}", messages(&checked),);
    }

    // --- TYPL-404/405 and doc metadata (§14) ------------------------------

    #[test]
    fn deprecated_with_reason_populates_ir_without_warning() {
        let checked = check_source(
            "app",
            "package app\n/// @deprecated \"use Velocity\"\ntype Speed : km/h [0.0..250.0 step 0.5]\n",
        );
        assert!(codes(&checked).is_empty(), "got: {:?}", checked.diagnostics);
        assert_eq!(
            decl(&checked, "Speed").deprecated.as_deref(),
            Some("use Velocity"),
        );
    }

    #[test]
    fn typl_405_deprecated_without_reason() {
        let checked = check_source(
            "app",
            "package app\n/// @deprecated\ntype Speed : km/h [0.0..250.0 step 0.5]\n",
        );
        assert_eq!(codes(&checked), vec!["TYPL-405"]);
        assert_eq!(checked.diagnostics[0].severity, Severity::Warning);
        // The declaration is still marked deprecated, with an empty reason.
        assert_eq!(decl(&checked, "Speed").deprecated.as_deref(), Some(""));
    }

    #[test]
    fn typl_404_blank_line_between_doc_and_definition() {
        let checked = check_source(
            "app",
            "package app\n/// Vehicle speed\n\ntype Speed : km/h [0.0..250.0 step 0.5]\n",
        );
        assert_eq!(codes(&checked), vec!["TYPL-404"]);
        assert_eq!(checked.diagnostics[0].severity, Severity::Warning);
        // The doc still attaches despite the gap.
        assert_eq!(decl(&checked, "Speed").doc, "Vehicle speed");
    }

    #[test]
    fn labels_land_in_the_ir() {
        let checked = check_source(
            "app",
            "package app\n/// @labels SAFETY(D), CALIBRATION\ntype Speed : km/h [0.0..250.0 step 0.5]\n",
        );
        assert!(codes(&checked).is_empty(), "got: {:?}", checked.diagnostics);
        assert_eq!(
            decl(&checked, "Speed").labels,
            vec!["SAFETY(D)", "CALIBRATION"],
        );
    }

    /// Every member carrier of ADR-0026 reads its doc into the IR: a struct
    /// field, an enum value, an enumset bit, a union arm and a command
    /// parameter.
    #[test]
    fn member_docs_reach_the_ir() {
        let checked = check_ridl(
            "app",
            "package app\n\
             struct S {\n  /// Doc 1.\n  a: boolean\n}\n\
             enum E {\n  /// Doc 2.\n  A = 1\n}\n\
             enumset F {\n  /// Doc 3.\n  X = 0\n}\n\
             union U {\n  /// Doc 4.\n  s: S\n}\n\
             interface I {\n  command c(\n    /// Doc 5.\n    a: S\n  ) @[..50ms]\n}\n",
        );
        assert!(codes(&checked).is_empty(), "got: {:?}", checked.diagnostics);
        let Some(v2::struct_member::Member::Field(field)) =
            &struct_def(&checked, "S").members[0].member
        else {
            panic!("`S` has a field");
        };
        assert_eq!(field.doc, "Doc 1.");
        assert_eq!(enum_def(&checked, "E").values[0].doc, "Doc 2.");
        let Some(v2::decl::Kind::EnumSetDef(set)) = &decl(&checked, "F").kind else {
            panic!("`F` is an enumset");
        };
        assert_eq!(set.bits[0].doc, "Doc 3.");
        assert_eq!(union_def(&checked, "U").arms[0].doc, "Doc 4.");
        let Some(v2::decl::Kind::CommandDef(command)) = &interaction(&checked, "c").kind else {
            panic!("`c` is a command");
        };
        assert_eq!(command.params[0].doc, "Doc 5.");
    }

    /// A struct field's `@labels` and `@deprecated` fill the field's own IR
    /// fields (typl §14, ADR-0026).
    #[test]
    fn field_labels_and_deprecated_fill_the_ir() {
        let checked = check_source(
            "app",
            "package app\nstruct S {\n  /// A flag.\n  /// @labels A, B\n  /// @deprecated \"x\"\n  a: boolean\n}\n",
        );
        assert!(codes(&checked).is_empty(), "got: {:?}", checked.diagnostics);
        let Some(v2::struct_member::Member::Field(field)) =
            &struct_def(&checked, "S").members[0].member
        else {
            panic!("`S` has a field");
        };
        assert_eq!(field.doc, "A flag.");
        assert_eq!(field.labels, ["A", "B"]);
        assert_eq!(field.deprecated.as_deref(), Some("x"));
    }

    /// TYPL-405 on a field, at the field's name, as on a declaration.
    #[test]
    fn typl_405_bare_deprecated_on_a_field() {
        let text = "package app\nstruct S {\n  /// @deprecated\n  a: boolean\n}\n";
        let checked = check_source("app", text);
        assert_eq!(codes(&checked), vec!["TYPL-405"]);
        let diagnostic = &checked.diagnostics[0];
        assert_eq!(diagnostic.severity, Severity::Warning);
        let range = diagnostic.primary.range;
        assert_eq!(
            &text[usize::from(range.start())..usize::from(range.end())],
            "a"
        );
        assert!(diagnostic.message.contains("`a`"), "{}", diagnostic.message);
        let Some(v2::struct_member::Member::Field(field)) =
            &struct_def(&checked, "S").members[0].member
        else {
            panic!("`S` has a field");
        };
        assert_eq!(field.deprecated.as_deref(), Some(""));
    }

    /// TYPL-405 on an interaction and on an interface, which also carry
    /// `deprecated`.
    #[test]
    fn typl_405_bare_deprecated_on_an_interaction_and_an_interface() {
        let text = format!(
            "{PRELUDE}/// @deprecated\ninterface I {{\n  /// @deprecated\n  signal speed : Speed @10ms\n}}\n"
        );
        let checked = check_ridl("app", &text);
        let checked = without_missing_docs(checked);
        assert_eq!(codes(&checked), vec!["TYPL-405", "TYPL-405"]);
        // The interface's envelope lowers after its members, so its
        // diagnostic comes second; the renderer sorts by position.
        let spans: Vec<&str> = checked
            .diagnostics
            .iter()
            .map(|diagnostic| {
                let range = diagnostic.primary.range;
                &text[usize::from(range.start())..usize::from(range.end())]
            })
            .collect();
        assert_eq!(spans, ["speed", "I"]);
        assert_eq!(
            interaction(&checked, "speed").deprecated.as_deref(),
            Some("")
        );
    }

    #[test]
    fn since_reaches_the_ir() {
        let checked = check_source(
            "app",
            "package app\n/// A pair.\n/// @since 1.2\nstruct S {\n  a: boolean\n}\n",
        );
        assert!(codes(&checked).is_empty(), "got: {:?}", checked.diagnostics);
        let decl = decl(&checked, "S");
        assert_eq!(decl.doc, "A pair.");
        assert_eq!(decl.since, ["1.2"]);
    }

    /// Two packages: `veh` with an enum and an `internal` type, and `app`,
    /// which holds `text` and imports nothing.
    fn check_beside_veh(text: &str) -> CheckedPackage {
        let mut db = RidlDatabase::default();
        let std = std_package(&mut db);
        let veh = package(
            &db,
            "veh",
            "package veh\nenum Gear { PARK = 1, DRIVE = 2 }\ninternal type Raw : integer [0..1]\n",
        );
        let app = package(&db, "app", text);
        let ws = Workspace::new(&db, vec![veh, app], BTreeMap::new());
        check_package(&db, ws, app, std)
    }

    /// The source text a diagnostic's primary span covers.
    fn primary_text<'a>(text: &'a str, diagnostic: &Diagnostic) -> &'a str {
        let range = diagnostic.primary.range;
        &text[usize::from(range.start())..usize::from(range.end())]
    }

    #[test]
    fn see_resolves_and_reaches_the_ir() {
        let checked = check_beside_veh(
            "package app\n/// A gear.\n/// @see veh.Gear\n/// @see veh.Gear.PARK\nstruct S {\n  a: boolean\n}\n",
        );
        assert!(codes(&checked).is_empty(), "got: {:?}", checked.diagnostics);
        let decl = decl(&checked, "S");
        assert_eq!(decl.doc, "A gear.");
        assert_eq!(
            decl.see,
            [
                v2::DocLink {
                    text: "veh.Gear".into(),
                    offset: 0,
                    len: 0,
                    target: "veh.Gear".into(),
                },
                v2::DocLink {
                    text: "veh.Gear.PARK".into(),
                    offset: 0,
                    len: 0,
                    target: "veh.Gear.PARK".into(),
                },
            ]
        );
        assert!(decl.links.is_empty());
    }

    /// IR `offset` and `len` are byte offsets into `doc`, so a multi-byte
    /// character before the link does not shift them.
    #[test]
    fn links_reach_the_ir_with_byte_offsets() {
        let checked = check_source(
            "app",
            "package app\ntype Speed : km/h [0.0..250.0 step 0.5]\n/// Größe in [Speed].\nstruct S {\n  a: boolean\n}\n",
        );
        assert!(codes(&checked).is_empty(), "got: {:?}", checked.diagnostics);
        let decl = decl(&checked, "S");
        assert_eq!(decl.doc, "Größe in [Speed].");
        let open = decl.doc.find('[').expect("the doc keeps the link");
        assert_eq!(open, 11, "byte index, not character index");
        assert_eq!(
            decl.links,
            [v2::DocLink {
                text: "Speed".into(),
                offset: open as u32,
                len: 7,
                target: "app.Speed".into(),
            }]
        );
        assert_eq!(&decl.doc[open..open + 7], "[Speed]");
    }

    #[test]
    fn unresolved_link_is_not_stored() {
        let text =
            "package app\n/// See [Nope] and [Gear].\n/// @see Also\nenum Gear {\n  PARK = 1\n}\n";
        let checked = check_source("app", text);
        let checked = without_missing_docs(checked);
        assert_eq!(codes(&checked), vec!["TYPL-401", "TYPL-401"]);
        let spans: Vec<&str> = checked
            .diagnostics
            .iter()
            .map(|diagnostic| primary_text(text, diagnostic))
            .collect();
        assert_eq!(spans, ["[Nope]", "Also"]);
        assert!(
            checked
                .diagnostics
                .iter()
                .all(|diagnostic| diagnostic.severity == Severity::Warning)
        );
        assert!(
            checked.diagnostics[0].message.contains("doc link `Nope`"),
            "{}",
            checked.diagnostics[0].message
        );
        assert!(
            checked.diagnostics[1]
                .message
                .contains("`@see` target `Also`"),
            "{}",
            checked.diagnostics[1].message
        );
        let decl = decl(&checked, "Gear");
        assert_eq!(decl.links.len(), 1);
        assert_eq!(decl.links[0].target, "app.Gear");
        assert!(decl.see.is_empty());
    }

    /// TYPL-401 names the reason: an `internal` declaration of another
    /// package, or a declaration with no such member.
    #[test]
    fn typl_401_names_the_reason() {
        let text =
            "package app\n/// [veh.Raw] and [veh.Gear.NEUTRAL].\nstruct S {\n  a: boolean\n}\n";
        let checked = check_beside_veh(text);
        assert_eq!(codes(&checked), vec!["TYPL-401", "TYPL-401"]);
        assert_eq!(primary_text(text, &checked.diagnostics[0]), "[veh.Raw]");
        assert!(
            checked.diagnostics[0].message.contains("`internal`"),
            "{}",
            checked.diagnostics[0].message
        );
        assert_eq!(
            primary_text(text, &checked.diagnostics[1]),
            "[veh.Gear.NEUTRAL]"
        );
        assert!(
            checked.diagnostics[1]
                .message
                .contains("`veh.Gear` has no member `NEUTRAL`"),
            "{}",
            checked.diagnostics[1].message
        );
        assert!(decl(&checked, "S").links.is_empty());
    }

    /// Links on every member carrier reach the IR: a field, an enum value, an
    /// enumset bit, a union arm, an interaction and a call parameter.
    #[test]
    fn member_doc_links_reach_the_ir() {
        let text = format!(
            "{PRELUDE}struct S {{\n  /// Field [Speed].\n  a: Speed\n}}\n\
             enum E {{\n  /// Value [S.a].\n  A = 1\n}}\n\
             enumset F {{\n  /// Bit [E.A].\n  X = 0\n}}\n\
             union U {{\n  /// Arm [E].\n  s: S\n}}\n\
             interface I {{\n  /// Command [U.s].\n  /// @see S\n  command c(\n    /// Param [F.X].\n    a: S\n  ) @[..50ms]\n}}\n"
        );
        let checked = check_ridl("app", &text);
        assert!(codes(&checked).is_empty(), "got: {:?}", checked.diagnostics);
        let Some(v2::struct_member::Member::Field(field)) =
            &struct_def(&checked, "S").members[0].member
        else {
            panic!("`S` has a field");
        };
        assert_eq!(field.links[0].target, "app.Speed");
        assert_eq!(enum_def(&checked, "E").values[0].links[0].target, "app.S.a");
        let Some(v2::decl::Kind::EnumSetDef(set)) = &decl(&checked, "F").kind else {
            panic!("`F` is an enumset");
        };
        assert_eq!(set.bits[0].links[0].target, "app.E.A");
        assert_eq!(union_def(&checked, "U").arms[0].links[0].target, "app.E");
        let command = interaction(&checked, "c");
        assert_eq!(command.links[0].target, "app.U.s");
        assert_eq!(command.see[0].target, "app.S");
        let Some(v2::decl::Kind::CommandDef(def)) = &command.kind else {
            panic!("`c` is a command");
        };
        assert_eq!(def.params[0].links[0].target, "app.F.X");
    }

    /// A `reserved` entry of a struct, an enum or a union is a carrier with no
    /// IR doc field, so its links are resolved for the diagnostic only: a
    /// broken link or `@see` there is TYPL-401, like everywhere else.
    #[test]
    fn broken_link_on_a_reserved_entry_is_typl_401() {
        let text = "package app\n\
                    struct S {\n  /// Replaced by [Nope].\n  reserved z\n  a: boolean\n}\n\
                    enum E {\n  /// Gone, see [S].\n  /// @see Missing\n  reserved OLD\n  A = 1\n}\n\
                    union U {\n  /// Was [Absent].\n  reserved w\n  s: S\n}\n";
        let checked = check_source("app", text);
        let checked = without_missing_docs(checked);
        assert_eq!(codes(&checked), vec!["TYPL-401", "TYPL-401", "TYPL-401"]);
        let spans: Vec<&str> = checked
            .diagnostics
            .iter()
            .map(|diagnostic| primary_text(text, diagnostic))
            .collect();
        assert_eq!(spans, ["[Nope]", "Missing", "[Absent]"]);
    }

    /// `@deprecated` and `@labels` keep today's behaviour beside the new tags
    /// (ADR-0026): the reason and the labels fill their fields, and a tag line
    /// is not in the body.
    #[test]
    fn deprecated_and_labels_unchanged() {
        let checked = check_source(
            "app",
            "package app\n/// A speed.\n/// @labels A, B\n/// @deprecated \"use Velocity\"\n/// @since 2.0\ntype Speed : km/h [0.0..250.0 step 0.5]\n",
        );
        assert!(codes(&checked).is_empty(), "got: {:?}", checked.diagnostics);
        let decl = decl(&checked, "Speed");
        assert_eq!(decl.doc, "A speed.");
        assert_eq!(decl.labels, ["A", "B"]);
        assert_eq!(decl.deprecated.as_deref(), Some("use Velocity"));
        assert_eq!(decl.since, ["2.0"]);
    }

    #[test]
    fn doc_body_lands_in_the_ir() {
        let checked = check_source(
            "app",
            "package app\n/// Vehicle speed over ground\ntype Speed : km/h [0.0..250.0 step 0.5]\n",
        );
        assert_eq!(decl(&checked, "Speed").doc, "Vehicle speed over ground");
    }

    // --- TYPL-109: string/bytes init conformance --------------------------

    #[test]
    fn typl_109_string_init_too_long() {
        let checked = check_source(
            "app",
            "package app\ntype Tag : string [0..4] = \"toolong\"\n",
        );
        assert_eq!(codes(&checked), vec!["TYPL-109"]);
        assert!(checked.diagnostics[0].message.contains("length"));
    }

    #[test]
    fn typl_109_string_init_does_not_match_pattern() {
        let checked = check_source(
            "app",
            "package app\ntype Code : string [1..8 matches /[A-Z]+/] = \"abc\"\n",
        );
        assert_eq!(codes(&checked), vec!["TYPL-109"]);
        assert_eq!(
            messages(&checked),
            ["init string `abc` does not match the type's `matches` pattern /[A-Z]+/"]
        );
    }

    #[test]
    fn several_match_clauses_name_each_failed_init_clause() {
        for clauses in [
            "matches /[0-9]/ matches /[A-Z]/",
            "matches /[0-9]/ matches CAPITAL",
        ] {
            let text = format!(
                "package app\nconst CAPITAL = /[A-Z]/\ntype T : string [0..8 {clauses}] = \"abc\"\n",
            );
            let checked = check_source("app", &text);
            assert_eq!(codes(&checked), ["TYPL-109", "TYPL-109"]);
            assert_eq!(
                messages(&checked),
                if clauses.ends_with("CAPITAL") {
                    [
                        "init string `abc` does not match the type's `matches` pattern /[0-9]/",
                        "init string `abc` does not match the type's `matches` pattern CAPITAL",
                    ]
                } else {
                    [
                        "init string `abc` does not match the type's `matches` pattern /[0-9]/",
                        "init string `abc` does not match the type's `matches` pattern /[A-Z]/",
                    ]
                }
            );
            for diagnostic in checked
                .diagnostics
                .iter()
                .filter(|d| d.code == DiagCode::TYPL_109)
            {
                assert_eq!(primary_text(&text, diagnostic), "\"abc\"");
            }
        }
    }

    #[test]
    fn several_match_clauses_name_only_the_second_failed_init_clause() {
        for (second, expected) in [("/[A-Z]/", "/[A-Z]/"), ("CAPITAL", "CAPITAL")] {
            let text = format!(
                "package app\n/// A capital character.\nconst CAPITAL = /[A-Z]/\n/// A constrained string.\ntype T : string [0..8 matches /.*[0-9].*/ matches {second}] = \"1a\"\n",
            );
            let checked = check_source("app", &text);
            assert_eq!(codes(&checked), ["TYPL-109"]);
            assert_eq!(
                messages(&checked),
                [format!(
                    "init string `1a` does not match the type's `matches` pattern {expected}"
                )]
            );
            assert_eq!(checked.diagnostics.len(), 1);
            assert_eq!(primary_text(&text, &checked.diagnostics[0]), "\"1a\"");
        }
    }

    #[test]
    fn several_match_clauses_check_every_init_clause() {
        for (value, expected) in [
            ("1a", vec!["TYPL-109"]),
            ("aA", vec!["TYPL-109"]),
            ("1A", vec![]),
        ] {
            let checked = check_source(
                "app",
                &format!(
                    "package app\ntype T : string [1..8 matches /.*[0-9].*/ matches /.*[A-Z].*/] = \"{value}\"\n",
                ),
            );
            assert_eq!(
                codes(&checked),
                expected,
                "value {value}: {:?}",
                checked.diagnostics
            );
        }
    }

    #[test]
    #[allow(deprecated)]
    fn several_match_clauses_lower_in_order_and_keep_first_legacy_pattern() {
        let checked = check_source(
            "app",
            "package app\ntype T : string [1..8 matches /.*[0-9].*/ matches /.*[A-Z].*/] = \"1A\"\n",
        );
        assert!(codes(&checked).is_empty(), "{:?}", checked.diagnostics);
        let constraint = type_def(&checked, "T").constraint.as_ref().unwrap();
        assert_eq!(
            constraint
                .matches
                .iter()
                .map(|clause| clause.pattern.as_deref())
                .collect::<Vec<_>>(),
            [Some("/.*[0-9].*/"), Some("/.*[A-Z].*/")]
        );
        assert_eq!(
            constraint.pattern.as_deref(),
            Some(r"/^(?:[^\n\r]*[0-9][^\n\r]*)$/")
        );
        assert_eq!(constraint.pattern_const, None);
    }

    #[test]
    fn several_match_clauses_have_no_derivable_init() {
        for clauses in ["matches /[0-9]/", "matches /[0-9]/ matches /[A-Z]/"] {
            let checked = check_source(
                "app",
                &format!("package app\ntype T : string [0..8 {clauses}]\n"),
            );
            assert_eq!(codes(&checked), ["TYPL-115"], "{clauses}");
            assert_eq!(type_def(&checked, "T").init, Some(iv(false, None)));
        }
    }

    #[test]
    fn several_match_clauses_validate_the_second_inline_regex() {
        let checked = check_source(
            "app",
            "package app\ntype T : string [1..8 matches /a/ matches /[/] = \"a\"\n",
        );
        assert_eq!(codes(&checked), ["TYPL-106"]);
        let diagnostic = checked
            .diagnostics
            .iter()
            .find(|diagnostic| diagnostic.code == DiagCode::TYPL_106)
            .unwrap();
        assert_eq!(
            primary_text(
                "package app\ntype T : string [1..8 matches /a/ matches /[/] = \"a\"\n",
                diagnostic
            ),
            "/[/"
        );
    }

    #[test]
    fn several_match_clauses_resolve_a_later_constant_for_named_field_init() {
        for (value, expected) in [
            ("1a", vec!["TYPL-115", "TYPL-109"]),
            ("1A", vec!["TYPL-115"]),
        ] {
            let checked = check_source(
                "app",
                &format!(
                    "package app\nconst CAPITAL = /.*[A-Z].*/\ntype T : string [1..8 matches /.*[0-9].*/ matches CAPITAL]\nstruct S {{ text : T = \"{value}\" }}\n",
                ),
            );
            assert_eq!(
                codes(&checked),
                expected,
                "value {value}: {:?}",
                checked.diagnostics
            );
            let constraint = type_def(&checked, "T").constraint.as_ref().unwrap();
            assert_eq!(constraint.matches.len(), 2);
            assert_eq!(
                constraint.matches[1].pattern_const.as_deref(),
                Some("CAPITAL")
            );
        }
    }

    #[test]
    fn conforming_string_init_is_clean() {
        let ok_len = check_source("app", "package app\ntype Tag : string [0..8] = \"hello\"\n");
        assert!(codes(&ok_len).is_empty(), "got: {:?}", ok_len.diagnostics);
        let ok_pattern = check_source(
            "app",
            "package app\ntype Code : string [1..8 matches /[A-Z]+/] = \"ABC\"\n",
        );
        assert!(
            codes(&ok_pattern).is_empty(),
            "got: {:?}",
            ok_pattern.diagnostics,
        );
    }

    // --- init derivation (§5.8) and TYPL-115 ------------------------

    /// A scalar `InitValue`.
    fn iv(derivable: bool, value: Option<&str>) -> v2::InitValue {
        v2::InitValue {
            derivable,
            value: value.map(str::to_string),
        }
    }

    /// The derived (or declared) init of struct `struct_name`'s field
    /// `field_name`.
    fn field_init(
        checked: &CheckedPackage,
        struct_name: &str,
        field_name: &str,
    ) -> Option<v2::InitValue> {
        struct_def(checked, struct_name)
            .members
            .iter()
            .find_map(|member| match member.member.as_ref()? {
                v2::struct_member::Member::Field(field) if field.name == field_name => {
                    Some(field.init.clone())
                }
                _ => None,
            })
            .flatten()
    }

    #[test]
    fn derived_boolean_init_is_false() {
        let checked = check_source("app", "package app\ntype Flag : boolean\n");
        assert!(codes(&checked).is_empty(), "got: {:?}", checked.diagnostics);
        assert_eq!(
            type_def(&checked, "Flag").init,
            Some(iv(true, Some("false")))
        );
    }

    #[test]
    fn derived_numeric_init_is_zero_in_range_else_min() {
        let in_range = check_source("app", "package app\ntype A : integer [0..20]\n");
        assert_eq!(type_def(&in_range, "A").init, Some(iv(true, Some("0"))));
        // `0` outside the range derives the minimum instead.
        let out = check_source("app", "package app\ntype B : integer [10..20]\n");
        assert_eq!(type_def(&out, "B").init, Some(iv(true, Some("10"))));
    }

    #[test]
    fn derived_string_init_is_empty_or_non_derivable() {
        // Bounds admit length 0: the empty string is the derived init.
        let empty = check_source("app", "package app\ntype S : string [0..8]\n");
        assert!(codes(&empty).is_empty(), "got: {:?}", empty.diagnostics);
        assert_eq!(type_def(&empty, "S").init, Some(iv(true, Some(""))));

        // A minimum length above 0 forbids the empty string: not derivable,
        // TYPL-115 (info).
        let bounded = check_source("app", "package app\ntype T : string [2..8]\n");
        assert_eq!(codes(&bounded), vec!["TYPL-115"]);
        assert_eq!(bounded.diagnostics[0].severity, Severity::Info);
        assert_eq!(type_def(&bounded, "T").init, Some(iv(false, None)));

        // A fixed-length bytes type is the same shape.
        let bytes = check_source("app", "package app\ntype H : bytes [32]\n");
        assert_eq!(codes(&bytes), vec!["TYPL-115"]);
        assert_eq!(type_def(&bytes, "H").init, Some(iv(false, None)));
    }

    #[test]
    fn match_typed_type_is_non_derivable_typl_115() {
        let checked = check_source(
            "app",
            "package app\ntype Code : string [1..8 matches /[A-Z]+/]\n",
        );
        assert_eq!(codes(&checked), vec!["TYPL-115"]);
        assert_eq!(checked.diagnostics[0].severity, Severity::Info);
        assert_eq!(type_def(&checked, "Code").init, Some(iv(false, None)));
    }

    #[test]
    fn derived_enum_field_init_is_zero_if_declared_else_lowest() {
        let with_zero = check_source(
            "app",
            "package app\nenum E { A = 0, B = 1 }\nstruct S { e : E }\n",
        );
        assert_eq!(field_init(&with_zero, "S", "e"), Some(iv(true, Some("0"))));
        // No 0: the lowest declared value is the default.
        let without_zero = check_source(
            "app",
            "package app\nenum F { A = 5, B = 3 }\nstruct S { f : F }\n",
        );
        assert_eq!(
            field_init(&without_zero, "S", "f"),
            Some(iv(true, Some("3")))
        );
    }

    #[test]
    fn derived_enumset_field_init_is_empty() {
        let checked = check_source(
            "app",
            "package app\nenum W { A = 0, B = 1 }\nenumset Flags : W\nstruct S { fl : Flags }\n",
        );
        assert!(codes(&checked).is_empty(), "got: {:?}", checked.diagnostics);
        assert_eq!(field_init(&checked, "S", "fl"), Some(iv(true, Some(""))));
    }

    #[test]
    fn derived_struct_field_inits_recurse_with_optional_absent() {
        let checked = check_source(
            "app",
            "package app\n\
             type Speed: km/h [0.0..250.0 step 0.5]\n\
             struct S {\n\
               count : integer [0..10]\n\
               speed : Speed\n\
               over  : Speed?\n\
             }\n",
        );
        assert!(codes(&checked).is_empty(), "got: {:?}", checked.diagnostics);
        // An inline numeric field derives 0-in-range.
        assert_eq!(
            field_init(&checked, "S", "count"),
            Some(iv(true, Some("0")))
        );
        // A named numeric type field materializes the type's init.
        assert_eq!(
            field_init(&checked, "S", "speed"),
            Some(iv(true, Some("0")))
        );
        // An optional field is absent — derivable, no value.
        assert_eq!(field_init(&checked, "S", "over"), Some(iv(true, None)));
    }

    #[test]
    fn derived_union_field_init_reflects_first_arm() {
        // First arm derivable (Speed): the union field is a derivable composite.
        let derivable = check_source(
            "app",
            "package app\n\
             type Speed  : km/h [0.0..250.0 step 0.5]\n\
             type Counter: integer [0..255]\n\
             union U { fast : Speed, count : Counter }\n\
             struct S { u : U }\n",
        );
        assert_eq!(field_init(&derivable, "S", "u"), Some(iv(true, None)));

        // First arm non-derivable (a `matches`-typed string): the union field is
        // not derivable.
        let non_derivable = check_source(
            "app",
            "package app\n\
             type Code   : string [1..8 matches /[A-Z]+/]\n\
             type Counter: integer [0..255]\n\
             union V { code : Code, count : Counter }\n\
             struct S { v : V }\n",
        );
        assert_eq!(field_init(&non_derivable, "S", "v"), Some(iv(false, None)));
    }

    #[test]
    fn union_init_propagates_first_arm_derivability_to_fields_and_signals() {
        let step = format!("1{}.0", "0".repeat(400));
        let checked = check_ridl(
            "app",
            &format!(
                "package app\ntype Bad : float [..-0.1 step {step}]\ntype Good : float [0.0..1.0 step 0.1]\ntype Label : string [1] = \"x\"\nunion U {{ bad : Bad, good : Good }}\nunion Nested {{ first : U, good : Good }}\nunion Valid {{ first : Good, bad : Bad }}\nunion Declared {{ first : Label }}\nstruct S {{ bad : U, nested : Nested, good : Valid, declared : Declared }}\ninterface I {{ signal bad : U @10ms, signal nested : Nested @10ms, signal good : Valid @10ms, signal declared : Declared @10ms }}\n"
            ),
        );
        assert_eq!(
            codes(&checked)
                .iter()
                .filter(|code| **code == "RIDL-109")
                .count(),
            2,
            "{:?}",
            checked.diagnostics
        );
        for (name, derivable) in [
            ("bad", false),
            ("nested", false),
            ("good", true),
            ("declared", true),
        ] {
            assert_eq!(
                field_init(&checked, "S", name),
                Some(iv(derivable, None)),
                "{name}"
            );
            assert_eq!(
                signal_def(&checked, name).init,
                Some(iv(derivable, None)),
                "{name}"
            );
        }
    }

    #[test]
    fn struct_signal_init_propagates_nonderivable_float_and_unique_map_fields() {
        let step = format!("1{}.0", "0".repeat(400));
        let checked = check_ridl(
            "app",
            &format!(
                "package app\ntype Bad : float [..-0.1 step {step}]\ntype Good : integer [0..10]\ntype Label : string [1]\nstruct BadFloat {{ value : Bad }}\nstruct BadMap {{ values : [integer : Good; 2..3] }}\nstruct BadInline {{ value : float [..-0.1 step {step}] }}\nstruct BadArray {{ values : [Bad; 1..2] }}\nstruct BadTuple {{ value : (first: Bad, second: Good) }}\nstruct Nested {{ value : BadMap }}\nstruct Valid {{ label : Label = \"x\", optional : Bad?, empty : [Bad; 0..2], emptyMap : [integer : Bad; 0..2], one : [integer : Good; 1..2] }}\nstruct Repeated {{ first : Valid, second : Valid }}\nunion FloatUnion {{ first : BadFloat }}\nunion MapUnion {{ first : BadMap }}\nstruct Holder {{ badFloat : BadFloat, badMap : BadMap, nested : Nested, valid : Valid, repeated : Repeated }}\ninterface I {{ signal badFloat : BadFloat @10ms, signal badMap : BadMap @10ms, signal nested : Nested @10ms, signal floatUnion : FloatUnion @10ms, signal mapUnion : MapUnion @10ms, signal valid : Valid @10ms, signal repeated : Repeated @10ms, signal badInline : BadInline @10ms, signal badArray : BadArray @10ms, signal badTuple : BadTuple @10ms }}\n"
            ),
        );
        assert_eq!(
            codes(&checked)
                .iter()
                .filter(|code| **code == "RIDL-109")
                .count(),
            8,
            "{:?}",
            checked.diagnostics
        );
        for (name, derivable) in [
            ("badFloat", false),
            ("badMap", false),
            ("nested", false),
            ("valid", true),
            ("repeated", true),
        ] {
            assert_eq!(
                field_init(&checked, "Holder", name),
                Some(iv(derivable, None)),
                "{name}"
            );
            assert_eq!(
                signal_def(&checked, name).init,
                Some(iv(derivable, None)),
                "{name}"
            );
        }
        for name in [
            "floatUnion",
            "mapUnion",
            "badInline",
            "badArray",
            "badTuple",
        ] {
            assert_eq!(signal_def(&checked, name).init, Some(iv(false, None)));
        }
    }

    #[test]
    fn shared_composite_derivation_finishes_within_a_bounded_process() {
        use std::io::Read as _;

        let mut child = std::process::Command::new(std::env::current_exe().unwrap())
            .args([
                "--exact",
                "check::tests::shared_composite_derivation_process_fixture",
                "--ignored",
                "--nocapture",
            ])
            .stdout(std::process::Stdio::piped())
            .spawn()
            .unwrap();
        let started = std::time::Instant::now();
        // A wide margin above normal compilation still bounds the exponential
        // regression. Kill and reap the child rather than leaving it running.
        loop {
            if let Some(status) = child.try_wait().unwrap() {
                assert!(
                    status.success(),
                    "shared composite fixture failed: {status}"
                );
                let mut output = String::new();
                child
                    .stdout
                    .take()
                    .unwrap()
                    .read_to_string(&mut output)
                    .unwrap();
                assert!(
                    output.contains("RIDL_SHARED_COMPOSITE_FIXTURE_COMPLETE"),
                    "shared composite fixture did not execute: {output}"
                );
                break;
            }
            if started.elapsed() >= std::time::Duration::from_secs(10) {
                child.kill().unwrap();
                child.wait().unwrap();
                panic!("shared composite derivation exceeded ten seconds");
            }
            std::thread::sleep(std::time::Duration::from_millis(10));
        }
    }

    #[test]
    #[ignore = "executed by the process-bounded traversal regression"]
    fn shared_composite_derivation_process_fixture() {
        let mut source = "package app\nstruct S0 { value : string [0..8] }\n".to_string();
        for level in 1..=22 {
            let previous = level - 1;
            source.push_str(&format!(
                "struct S{level} {{ first : S{previous}, second : S{previous} }}\n"
            ));
        }
        source.push_str("interface I { signal value : S22 @10ms }\n");
        let started = std::time::Instant::now();
        let checked = check_ridl("app", &source);
        assert!(codes(&checked).is_empty(), "{:?}", checked.diagnostics);
        assert_eq!(signal_def(&checked, "value").init, Some(iv(true, None)));
        eprintln!("shared composite source checked in {:?}", started.elapsed());
        println!("RIDL_SHARED_COMPOSITE_FIXTURE_COMPLETE");
    }

    #[test]
    fn composite_derivation_checks_every_required_position() {
        let prefix = "package app\ntype Good : integer [0..10]\ntype Label : string [1]\n";
        for fields in [
            "first : Good, second : Label",
            "value : (first: Good, second: Label)",
            "value : [Label : Good; 1..2]",
            "value : [integer : Label; 1..2]",
            "value : string [1]",
            "value : string [0..8 matches /a+/]",
            "value : bytes [1]",
        ] {
            let checked = check_ridl(
                "app",
                &format!(
                    "{prefix}struct Payload {{ {fields} }}\nstruct Holder {{ value : Payload }}\ninterface I {{ signal value : Payload @10ms }}\n"
                ),
            );
            assert_eq!(
                field_init(&checked, "Holder", "value"),
                Some(iv(false, None)),
                "{fields}: {:?}",
                checked.diagnostics
            );
            assert_eq!(signal_def(&checked, "value").init, Some(iv(false, None)));
            assert_eq!(
                codes(&checked)
                    .iter()
                    .filter(|code| **code == "RIDL-109")
                    .count(),
                1,
                "{fields}: {:?}",
                checked.diagnostics
            );
        }
        for fields in [
            "first : Good, second : Good",
            "value : (first: Good, second: Good)",
            "value : [integer : Good; 1..2]",
            "value : string [0..8]",
            "value : bytes [0..8]",
        ] {
            let checked = check_ridl(
                "app",
                &format!(
                    "{prefix}struct Payload {{ {fields} }}\ninterface I {{ signal value : Payload @10ms }}\n"
                ),
            );
            assert_eq!(
                signal_def(&checked, "value").init,
                Some(iv(true, None)),
                "{fields}: {:?}",
                checked.diagnostics
            );
            assert!(!codes(&checked).contains(&"RIDL-109"));
        }
    }

    #[test]
    fn imported_composite_derivation_uses_its_defining_package() {
        let mut db = RidlDatabase::default();
        let std = std_package(&mut db);
        let common = package(
            &db,
            "common",
            "package common\nconst N = 1\ntype Good : integer [0..10]\nstruct Payload { first : Good, second : string [N] }\n",
        );
        let app = ridl_package(
            &db,
            "app",
            "package app\nconst N = 0\ntype Good : string [0..8]\nimport common.Payload\nstruct Holder { value : Payload }\ninterface I { signal value : Payload @10ms }\n",
        );
        let workspace = Workspace::new(&db, vec![common, app], BTreeMap::new());
        let checked = check_package(&db, workspace, app, std);
        assert_eq!(
            codes(&checked),
            vec!["RIDL-109"],
            "{:?}",
            checked.diagnostics
        );
        assert_eq!(
            field_init(&checked, "Holder", "value"),
            Some(iv(false, None))
        );
        assert_eq!(signal_def(&checked, "value").init, Some(iv(false, None)));
    }

    #[test]
    fn composite_derivation_cache_keeps_package_qualified_identity() {
        let mut db = RidlDatabase::default();
        let std = std_package(&mut db);
        let common = package(
            &db,
            "common",
            "package common\nstruct Payload { value : string [0..8] }\n",
        );
        let other = package(
            &db,
            "other",
            "package other\nstruct Payload { value : string [1] }\n",
        );
        let app = ridl_package(
            &db,
            "app",
            "package app\nstruct Holder { first : common.Payload, second : other.Payload }\nstruct Container { value : Holder }\ninterface I { signal value : Holder @10ms }\n",
        );
        let workspace = Workspace::new(&db, vec![common, other, app], BTreeMap::new());
        let checked = check_package(&db, workspace, app, std);
        assert_eq!(
            codes(&checked),
            vec!["RIDL-109"],
            "{:?}",
            checked.diagnostics
        );
        assert_eq!(
            field_init(&checked, "Holder", "first"),
            Some(iv(true, None))
        );
        assert_eq!(
            field_init(&checked, "Holder", "second"),
            Some(iv(false, None))
        );
        assert_eq!(
            field_init(&checked, "Container", "value"),
            Some(iv(false, None))
        );
        assert_eq!(signal_def(&checked, "value").init, Some(iv(false, None)));
    }

    #[test]
    fn recursive_union_init_is_not_derivable() {
        let checked = check_source(
            "app",
            "package app\nunion U { first : V }\nunion V { first : U }\nstruct S { value : U }\n",
        );
        assert!(codes(&checked).contains(&"TYPL-206"));
        assert_eq!(field_init(&checked, "S", "value"), Some(iv(false, None)));
    }

    #[test]
    fn derived_tuple_field_init_is_a_derivable_composite() {
        let checked = check_source(
            "app",
            "package app\ntype Speed: km/h [0.0..250.0 step 0.5]\nstruct S { range : (min: Speed, max: Speed) }\n",
        );
        assert_eq!(field_init(&checked, "S", "range"), Some(iv(true, None)));
    }

    #[test]
    fn derived_collection_field_init_follows_the_min_count() {
        // A fixed array of a derivable element is derivable.
        let array = check_source(
            "app",
            "package app\ntype Speed: km/h [0.0..250.0 step 0.5]\nstruct S { xs : [Speed; 8] }\n",
        );
        assert_eq!(field_init(&array, "S", "xs"), Some(iv(true, None)));

        // A `min = 0` collection is empty, hence derivable regardless of its
        // (non-derivable) element types.
        let empty_map = check_source(
            "app",
            "package app\nstruct S { m : [Label : Name; 0..4] }\n",
        );
        assert_eq!(field_init(&empty_map, "S", "m"), Some(iv(true, None)));

        // A `min > 0` array of a non-derivable element (a `matches`-typed
        // `ridl.std.Name`) is not derivable.
        let bounded = check_source("app", "package app\nstruct S { names : [Name; 1..4] }\n");
        assert_eq!(field_init(&bounded, "S", "names"), Some(iv(false, None)));
    }

    #[test]
    fn typl_109_declared_init_out_of_range_type_and_field() {
        // Type level (§5.8 declared init).
        let type_level = check_source(
            "app",
            "package app\ntype Speed: km/h [0.0..250.0 step 0.5] = 300.0\n",
        );
        assert_eq!(codes(&type_level), vec!["TYPL-109"]);
        // Field level — an inline numeric field init out of range.
        let field_level = check_source(
            "app",
            "package app\nstruct S { speed : integer [0..250] = 300 }\n",
        );
        assert_eq!(codes(&field_level), vec!["TYPL-109"]);
    }

    /// The T14 field-init obligation: a too-long string field init through a
    /// named string `type` now fires TYPL-109 (it passed silently before init derivation).
    #[test]
    fn typl_109_string_field_init_too_long_via_named_type() {
        let checked = check_source(
            "app",
            "package app\ntype Tag : string [0..4]\nstruct S { tag : Tag = \"toolong\" }\n",
        );
        assert_eq!(codes(&checked), vec!["TYPL-109"]);
        assert!(checked.diagnostics[0].message.contains("length"));
    }

    /// The inline-scalar analogue of the T14 obligation.
    #[test]
    fn typl_109_string_field_init_too_long_inline() {
        let checked = check_source(
            "app",
            "package app\nstruct S { tag : string [0..4] = \"toolong\" }\n",
        );
        assert_eq!(codes(&checked), vec!["TYPL-109"]);
        assert!(checked.diagnostics[0].message.contains("length"));
    }

    /// A field init that violates the named type's `matches` pattern fires
    /// TYPL-109 (the `matches`-typed `Code` itself is TYPL-115).
    #[test]
    fn typl_109_string_field_init_violates_named_pattern() {
        let checked = check_source(
            "app",
            "package app\ntype Code : string [1..8 matches /[A-Z]+/]\nstruct S { code : Code = \"abc\" }\n",
        );
        assert!(
            codes(&checked).contains(&"TYPL-109"),
            "got: {:?}",
            checked.diagnostics,
        );
        assert!(
            checked
                .diagnostics
                .iter()
                .any(|diagnostic| diagnostic.message.contains("pattern")),
        );
    }

    #[test]
    fn conforming_string_field_init_via_named_type_is_clean() {
        let checked = check_source(
            "app",
            "package app\ntype Tag : string [0..8]\nstruct S { tag : Tag = \"hello\" }\n",
        );
        assert!(codes(&checked).is_empty(), "got: {:?}", checked.diagnostics);
    }

    /// The minor T14 obligation: a `const = const` init whose resolved numeric
    /// value violates the const's declared range is TYPL-108 (only direct
    /// numeric literals reached the check before init derivation).
    #[test]
    fn typl_108_constref_init_out_of_range() {
        let checked = check_source(
            "app",
            "package app\ntype Speed: km/h [0.0..250.0 step 0.5]\nconst BASE = 300.0\nconst FAST : Speed = BASE\n",
        );
        assert_eq!(codes(&checked), vec!["TYPL-108"]);
        assert!(checked.diagnostics[0].message.contains("FAST"));
    }

    // --- the interaction structural pass ----------------------------

    /// A single-file workspace-member package whose one file is `.ridl`.
    fn ridl_package(db: &RidlDatabase, name: &str, text: &str) -> Package {
        let file = InputFile::new(
            db,
            format!("{}.ridl", name.replace('.', "/")),
            text.to_string(),
        );
        Package::new(
            db,
            name.to_string(),
            name.to_string(),
            vec![file],
            PackageOrigin::WorkspaceMember,
            BTreeMap::new(),
            TimingDefaults::default(),
            None,
        )
    }

    /// A `.ridl` package `name` that belongs to the unit `unit`.
    fn ridl_package_in_unit(db: &RidlDatabase, name: &str, unit: &str, text: &str) -> Package {
        let file = InputFile::new(
            db,
            format!("{}.ridl", name.replace('.', "/")),
            text.to_string(),
        );
        Package::new(
            db,
            name.to_string(),
            unit.to_string(),
            vec![file],
            PackageOrigin::WorkspaceMember,
            BTreeMap::new(),
            TimingDefaults::default(),
            None,
        )
    }

    /// A single-file `.ridl` package carrying configured `[defaults]` timing
    /// strings (the raw strings the checker parses, ridl §9.1 and §9.3).
    fn ridl_package_with_default(
        db: &RidlDatabase,
        name: &str,
        text: &str,
        defaults: TimingDefaults,
    ) -> Package {
        let file = InputFile::new(
            db,
            format!("{}.ridl", name.replace('.', "/")),
            text.to_string(),
        );
        Package::new(
            db,
            name.to_string(),
            name.to_string(),
            vec![file],
            PackageOrigin::WorkspaceMember,
            BTreeMap::new(),
            defaults,
            None,
        )
    }

    /// `[defaults]` with only `timing` configured.
    fn timing_default(timing: &str) -> TimingDefaults {
        TimingDefaults {
            timing: Some(timing.to_string()),
            ..Default::default()
        }
    }

    /// Checks a single-package workspace whose one file is a `.ridl` file.
    fn check_ridl(name: &str, text: &str) -> CheckedPackage {
        let mut db = RidlDatabase::default();
        let std = std_package(&mut db);
        let pkg = ridl_package(&db, name, text);
        let ws = Workspace::new(&db, vec![pkg], BTreeMap::new());
        check_package(&db, ws, pkg, std)
    }

    /// The diagnostic messages, in order, without those of TYPL-406
    /// (`missing-docs`), as [`codes`] leaves them out.
    fn messages(checked: &CheckedPackage) -> Vec<&str> {
        checked
            .diagnostics
            .iter()
            .filter(|diagnostic| diagnostic.code != DiagCode::TYPL_406)
            .map(|diagnostic| diagnostic.message.as_str())
            .collect()
    }

    /// A clean vocabulary prefix for interaction tests.
    #[test]
    fn declared_init_rejects_wrong_scalar_kinds_at_every_site() {
        for (backing, init) in [
            ("integer [0..10]", "true"),
            ("integer [0..10]", "\"text\""),
            ("integer [0..10]", "1.5"),
            ("boolean", "1"),
            ("string [0..10]", "1"),
            ("bytes [0..10]", "false"),
            ("float [0.0..10.0 step 1.0]", "FLAG"),
            ("string [0..10]", "FLAG"),
            ("integer [0..10]", "TEXT"),
            ("integer [0..10]", "PATTERN"),
            ("boolean", "NUMBER"),
            ("string [0..10]", "NUMBER"),
        ] {
            let prefix = "package app\nconst FLAG = true\nconst TEXT = \"text\"\nconst NUMBER = 1\nconst PATTERN = /a/\n";
            let ty = check_source("app", &format!("{prefix}type T : {backing} = {init}\n"));
            assert!(
                codes(&ty).contains(&"TYPL-109"),
                "type {backing} = {init}: {:?}",
                ty.diagnostics
            );
            let field = check_source(
                "app",
                &format!("{prefix}type T : {backing}\nstruct S {{ value : T = {init} }}\n"),
            );
            assert!(
                codes(&field).contains(&"TYPL-109"),
                "field {backing} = {init}: {:?}",
                field.diagnostics
            );
            let signal = check_ridl(
                "app",
                &format!(
                    "{prefix}type T : {backing}\ninterface I {{ signal value : T = {init} @10ms }}\n"
                ),
            );
            assert!(
                codes(&signal).contains(&"RIDL-110"),
                "signal {backing} = {init}: {:?}",
                signal.diagnostics
            );
        }
    }

    #[test]
    fn declared_init_rejects_values_off_the_exact_step_grid() {
        for init in ["0.2", "BAD"] {
            let prefix = "package app\nconst BAD = 0.2\n";
            let backing = "float [0.1..1.1 step 0.2]";
            let ty = check_source("app", &format!("{prefix}type T : {backing} = {init}\n"));
            assert!(codes(&ty).contains(&"TYPL-109"), "{:?}", ty.diagnostics);
            for field_type in ["T", backing] {
                let field = check_source(
                    "app",
                    &format!(
                        "{prefix}type T : {backing}\nstruct S {{ value : {field_type} = {init} }}\n"
                    ),
                );
                assert!(
                    codes(&field).contains(&"TYPL-109"),
                    "{:?}",
                    field.diagnostics
                );
            }
            let signal = check_ridl(
                "app",
                &format!(
                    "{prefix}type T : {backing}\ninterface I {{ signal value : T = {init} @10ms }}\n"
                ),
            );
            assert!(
                codes(&signal).contains(&"RIDL-110"),
                "{:?}",
                signal.diagnostics
            );
        }
        let valid = check_ridl(
            "app",
            "package app\ntype T : float [0.1..1.1 step 0.2] = 0.3\nstruct S { value : T = 0.7 }\ninterface I { signal value : T = 1.1 @10ms }\n",
        );
        assert!(codes(&valid).is_empty(), "{:?}", valid.diagnostics);
    }

    #[test]
    fn declared_init_checks_enum_members_and_refuses_composite_literals() {
        let prefix = "package app\ntype Count : integer [0..10]\nenum Mode { OFF = 0, ON = 2 }\nstruct Record { value : Count }\nunion Choice { record : Record }\n";
        for (target, init) in [
            ("Mode", "42"),
            ("Mode", "true"),
            ("Record", "5"),
            ("Choice", "5"),
        ] {
            let field = check_source(
                "app",
                &format!("{prefix}struct S {{ value : {target} = {init} }}\n"),
            );
            assert!(
                codes(&field).contains(&"TYPL-109"),
                "{target}: {:?}",
                field.diagnostics
            );
            let signal = check_ridl(
                "app",
                &format!("{prefix}interface I {{ signal value : {target} = {init} @10ms }}\n"),
            );
            assert!(
                codes(&signal).contains(&"RIDL-110"),
                "{target}: {:?}",
                signal.diagnostics
            );
        }
        let valid = check_ridl(
            "app",
            &format!(
                "{prefix}const ACTIVE = 2\nstruct S {{ value : Mode = 2.0 }}\ninterface I {{ signal value : Mode = ACTIVE @10ms }}\n"
            ),
        );
        assert!(codes(&valid).is_empty(), "{:?}", valid.diagnostics);
    }

    #[test]
    fn declared_init_refuses_enumset_scalar_overrides() {
        let prefix = "package app\nenumset Flags { FIRST = 0, SECOND = 1 }\nconst MASK = 1\n";
        for init in ["1", "MASK", "\"\""] {
            let field = check_source(
                "app",
                &format!("{prefix}struct S {{ flags : Flags = {init} }}\n"),
            );
            assert_eq!(codes(&field), vec!["TYPL-109"], "{:?}", field.diagnostics);
            let signal = check_ridl(
                "app",
                &format!("{prefix}interface I {{ signal flags : Flags = {init} @10ms }}\n"),
            );
            assert_eq!(codes(&signal), vec!["RIDL-110"], "{:?}", signal.diagnostics);
        }
    }

    #[test]
    fn primitive_and_inline_scalar_field_inits_validate_kind_and_integrality() {
        for (target, invalid, valid) in [
            ("boolean", vec!["1", "\"x\""], vec!["true", "false"]),
            ("integer", vec!["true", "\"x\"", "1.5"], vec!["1", "1.0"]),
            ("float", vec!["true", "\"x\""], vec!["1", "1.5"]),
            (
                "integer [0..10]",
                vec!["true", "\"x\"", "1.5"],
                vec!["1", "1.0"],
            ),
            (
                "float [0.0..10.0 step 0.5]",
                vec!["true", "\"x\""],
                vec!["1", "1.5"],
            ),
            ("string [0..8]", vec!["true", "1"], vec!["\"x\""]),
            ("bytes [0..8]", vec!["false", "1"], vec!["\"x\""]),
        ] {
            let warnings = match target {
                "integer" => vec!["TYPL-101"],
                "float" => vec!["TYPL-102"],
                _ => Vec::new(),
            };
            for literal in invalid {
                for init in [literal, "RAW"] {
                    let checked = check_source(
                        "app",
                        &format!(
                            "package app\nconst RAW = {literal}\nstruct S {{ value : {target} = {init} }}\n"
                        ),
                    );
                    let mut expected = warnings.clone();
                    expected.push("TYPL-109");
                    assert_eq!(
                        codes(&checked),
                        expected,
                        "{target} = {init}: {:?}",
                        checked.diagnostics
                    );
                }
            }
            for init in valid {
                let checked = check_source(
                    "app",
                    &format!("package app\nstruct S {{ value : {target} = {init} }}\n"),
                );
                assert_eq!(
                    codes(&checked),
                    warnings,
                    "{target} = {init}: {:?}",
                    checked.diagnostics
                );
                assert!(field_init(&checked, "S", "value").unwrap().derivable);
            }
        }
    }

    #[test]
    fn inline_collection_and_tuple_inits_refuse_scalar_overrides() {
        let prefix = "package app\ntype Count : integer [0..10]\nconst FIVE = 5\n";
        for target in [
            "[Count; 1..2]",
            "[integer : Count; 1..2]",
            "(left: Count, right: Count)",
        ] {
            let derived =
                check_source("app", &format!("{prefix}struct S {{ value : {target} }}\n"));
            assert!(
                codes(&derived).is_empty(),
                "{target}: {:?}",
                derived.diagnostics
            );
            assert_eq!(field_init(&derived, "S", "value"), Some(iv(true, None)));
            for init in ["5", "FIVE"] {
                let checked = check_source(
                    "app",
                    &format!("{prefix}struct S {{ value : {target} = {init} }}\n"),
                );
                assert_eq!(
                    codes(&checked),
                    vec!["TYPL-109"],
                    "{target} = {init}: {:?}",
                    checked.diagnostics
                );
            }
        }
    }

    #[test]
    fn derived_numeric_init_respects_step_at_every_site() {
        for (minimum, expected) in [("-0.1", "-0.1"), ("-0.2", "0")] {
            let checked = check_ridl(
                "app",
                &format!(
                    "package app\ntype T : float [{minimum}..1.0 step 0.2]\nstruct S {{ named : T, inline : float [{minimum}..1.0 step 0.2] }}\ninterface I {{ signal value : T @10ms }}\n"
                ),
            );
            assert!(codes(&checked).is_empty(), "{:?}", checked.diagnostics);
            assert_eq!(type_def(&checked, "T").init, Some(iv(true, Some(expected))));
            for name in ["named", "inline"] {
                assert_eq!(
                    field_init(&checked, "S", name),
                    Some(iv(true, Some(expected)))
                );
            }
            let Some(v2::decl::Kind::SignalDef(signal)) = &interaction(&checked, "value").kind
            else {
                panic!("expected signal");
            };
            assert_eq!(signal.init, Some(iv(true, Some(expected))));
        }
    }

    #[test]
    fn derived_open_minimum_numeric_init_stays_on_the_step_grid() {
        let checked = check_ridl(
            "app",
            "package app\ntype T : float [..-0.1 step 0.2]\nstruct S { value : T }\ninterface I { signal value : T @10ms }\n",
        );
        assert_eq!(codes(&checked), vec!["TYPL-102"]);
        assert_eq!(type_def(&checked, "T").init, Some(iv(true, Some("-0.2"))));
        assert_eq!(
            field_init(&checked, "S", "value"),
            Some(iv(true, Some("-0.2")))
        );
        let Some(v2::decl::Kind::SignalDef(signal)) = &interaction(&checked, "value").kind else {
            panic!("expected signal");
        };
        assert_eq!(signal.init, Some(iv(true, Some("-0.2"))));
    }

    #[test]
    fn derived_float_and_unit_init_stays_within_the_finite_backing_domain() {
        let maximum = (num_bigint::BigInt::from(1u64 << 53) - 1u32) << 971u32;
        for (step, expected) in [
            (maximum.to_string(), Some(format!("-{maximum}"))),
            ((&maximum + 1u32).to_string(), None),
            (format!("1{}", "0".repeat(400)), None),
        ] {
            for backing in ["float", "km/h"] {
                let checked = check_ridl(
                    "app",
                    &format!(
                        "package app\ntype T : {backing} [..-0.1 step {step}.0]\nstruct S {{ named : T, inline : float [..-0.1 step {step}.0] }}\ninterface I {{ signal value : T @10ms }}\n"
                    ),
                );
                let derivable = expected.is_some();
                let expected = iv(derivable, expected.as_deref());
                assert_eq!(
                    type_def(&checked, "T").init.as_ref(),
                    Some(&expected),
                    "{backing}: {:?}",
                    checked.diagnostics
                );
                for name in ["named", "inline"] {
                    assert_eq!(field_init(&checked, "S", name), Some(expected.clone()));
                }
                assert_eq!(signal_def(&checked, "value").init, Some(expected));
                for code in ["TYPL-115", "RIDL-109"] {
                    assert_eq!(
                        codes(&checked).contains(&code),
                        !derivable,
                        "{backing}: {:?}",
                        checked.diagnostics
                    );
                }
            }
        }
    }

    #[test]
    fn declared_float_init_and_typed_constants_require_finite_backing_values() {
        let maximum = (num_bigint::BigInt::from(1u64 << 53) - 1u32) << 971u32;
        for (step, valid) in [
            (maximum.to_string(), true),
            ((maximum + 1u32).to_string(), false),
            (format!("1{}", "0".repeat(400)), false),
        ] {
            for sign in ["", "-"] {
                let value = format!("{sign}{step}.0");
                let bounds = if sign.is_empty() { "0.0.." } else { "..0.0" };
                let constraint = format!("[{bounds} step {step}.0]");
                let prefix =
                    format!("package app\ntype T : float {constraint}\nconst RAW = {value}\n");
                for init in [value.clone(), "RAW".to_string()] {
                    for (source, code, count) in [
                        (
                            format!(
                                "package app\ntype T : float {constraint} = {init}\nconst RAW = {value}\n"
                            ),
                            "TYPL-109",
                            1,
                        ),
                        (
                            format!(
                                "{prefix}struct S {{ named : T = {init}, inline : float {constraint} = {init} }}\n"
                            ),
                            "TYPL-109",
                            2,
                        ),
                        (
                            format!("{prefix}interface I {{ signal value : T = {init} @10ms }}\n"),
                            "RIDL-110",
                            1,
                        ),
                    ] {
                        let checked = check_ridl("app", &source);
                        let actual = codes(&checked)
                            .into_iter()
                            .filter(|actual| *actual == code)
                            .count();
                        assert_eq!(
                            actual,
                            if valid { 0 } else { count },
                            "{source}: {:?}",
                            checked.diagnostics
                        );
                    }
                    for target in ["T", "float"] {
                        let checked = check_source(
                            "app",
                            &format!("{prefix}const VALUE : {target} = {init}\n"),
                        );
                        assert_eq!(
                            !codes(&checked).contains(&"TYPL-108"),
                            valid,
                            "{target}={init}: {:?}",
                            checked.diagnostics
                        );
                    }
                }
            }
        }
    }

    #[test]
    fn declared_init_refuses_unresolved_constant_references() {
        let checked = check_source("app", "package app\ntype T : integer [0..10] = MISSING\n");
        assert_eq!(codes(&checked), vec!["TYPL-109"]);
        let prefix = "package app\ntype T : integer [0..10]\nenum Mode { OFF = 0, ON = 1 }\n";
        for target in ["T", "Mode"] {
            let field = check_source(
                "app",
                &format!("{prefix}struct S {{ value : {target} = MISSING }}\n"),
            );
            assert_eq!(codes(&field), vec!["TYPL-109"], "{:?}", field.diagnostics);
            let signal = check_ridl(
                "app",
                &format!("{prefix}interface I {{ signal value : {target} = MISSING @10ms }}\n"),
            );
            assert_eq!(codes(&signal), vec!["RIDL-110"], "{:?}", signal.diagnostics);
        }
    }

    #[test]
    fn imported_string_init_constraints_use_the_defining_package() {
        for (constraint, init, local) in [
            ("[N]", "abc", "const N = 3"),
            ("[0..8 matches PATTERN]", "bbb", "const PATTERN = /b+/"),
        ] {
            let mut db = RidlDatabase::default();
            let std = std_package(&mut db);
            let common = package(
                &db,
                "common",
                &format!(
                    "package common\nconst N = 2\nconst PATTERN = /a+/\ntype Label : string {constraint}\n"
                ),
            );
            let app = ridl_package(
                &db,
                "app",
                &format!(
                    "package app\nimport common.Label\n{local}\nstruct S {{ label : Label = \"{init}\" }}\ninterface I {{ signal label : Label = \"{init}\" @10ms }}\n"
                ),
            );
            let ws = Workspace::new(&db, vec![common, app], BTreeMap::new());
            let checked = check_package(&db, ws, app, std);
            assert_eq!(
                codes(&checked),
                vec!["TYPL-109", "RIDL-110"],
                "{:?}",
                checked.diagnostics
            );
        }
    }

    #[test]
    fn bytes_init_bounds_measure_utf8_bytes_at_every_site() {
        let ty = check_source("app", "package app\ntype T : bytes [1] = \"é\"\n");
        assert_eq!(codes(&ty), vec!["TYPL-109"], "{:?}", ty.diagnostics);
        let fields = check_source(
            "app",
            "package app\ntype T : bytes [1]\nstruct S { named : T = \"é\", inline : bytes [1] = \"é\" }\n",
        );
        assert_eq!(
            codes(&fields),
            vec!["TYPL-115", "TYPL-109", "TYPL-109"],
            "{:?}",
            fields.diagnostics
        );
        let signal = check_ridl(
            "app",
            "package app\ntype T : bytes [1]\ninterface I { signal value : T = \"é\" @10ms }\n",
        );
        assert_eq!(
            codes(&signal),
            vec!["TYPL-115", "RIDL-110"],
            "{:?}",
            signal.diagnostics
        );
        let valid = check_ridl(
            "app",
            "package app\ntype Text : string [1] = \"é\"\ntype Octets : bytes [2] = \"é\"\nstruct S { text : Text = \"é\", octets : Octets = \"é\" }\ninterface I { signal text : Text = \"é\" @10ms, signal octets : Octets = \"é\" @10ms }\n",
        );
        assert!(codes(&valid).is_empty(), "{:?}", valid.diagnostics);
    }

    #[test]
    fn typed_constants_respect_the_exact_step_grid() {
        for init in ["0.35", "VALUE"] {
            let checked = check_source(
                "app",
                &format!(
                    "package app\ntype F : float [0.0..1.0 step 0.1]\nconst VALUE = 0.35\nconst BAD : F = {init}\n"
                ),
            );
            assert_eq!(
                codes(&checked),
                vec!["TYPL-108"],
                "{:?}",
                checked.diagnostics
            );
        }
        let valid = check_source(
            "app",
            "package app\ntype F : float [0.0..1.0 step 0.1]\nconst VALUE = 0.3\nconst GOOD : F = VALUE\nconst DIRECT : F = 0.3\n",
        );
        assert!(codes(&valid).is_empty(), "{:?}", valid.diagnostics);
    }

    #[test]
    fn imported_typed_constant_step_uses_the_defining_package() {
        let mut db = RidlDatabase::default();
        let std = std_package(&mut db);
        let common = package(
            &db,
            "common",
            "package common\nconst MIN = 0.1\nconst STEP = 0.2\ntype F : float [MIN..1.1 step STEP]\n",
        );
        let app = package(
            &db,
            "app",
            "package app\nimport common.F\nconst MIN = 0.0\nconst STEP = 0.1\nconst BAD : F = 0.2\nconst GOOD : F = 0.3\n",
        );
        let ws = Workspace::new(&db, vec![common, app], BTreeMap::new());
        let checked = check_package(&db, ws, app, std);
        assert_eq!(
            codes(&checked),
            vec!["TYPL-108"],
            "{:?}",
            checked.diagnostics
        );
        assert!(checked.diagnostics[0].message.contains("BAD"));
    }

    #[test]
    fn typed_numeric_constants_reject_wrong_value_kinds() {
        for (backing, literal) in [
            ("float [0.0..1.0 step 0.1]", "true"),
            ("float [0.0..1.0 step 0.1]", "\"text\""),
            ("float [0.0..1.0 step 0.1]", "/a/"),
            ("integer [0..10]", "1.5"),
        ] {
            for init in [literal, "VALUE"] {
                let checked = check_source(
                    "app",
                    &format!(
                        "package app\ntype T : {backing}\nconst VALUE = {literal}\nconst BAD : T = {init}\n"
                    ),
                );
                assert_eq!(
                    codes(&checked),
                    vec!["TYPL-108"],
                    "{:?}",
                    checked.diagnostics
                );
            }
        }
    }

    const PRELUDE: &str = "package app\ntype Speed: km/h [0.0..300.0 step 0.5]\n";

    #[test]
    fn ridl_104_return_type_on_command() {
        let bad = check_ridl(
            "app",
            &format!("{PRELUDE}interface I {{\n  command reset(): Speed @[..50ms]\n}}\n"),
        );
        assert_eq!(codes(&bad), vec!["RIDL-104"]);

        let good = check_ridl(
            "app",
            &format!("{PRELUDE}interface I {{\n  command reset() @[..50ms]\n}}\n"),
        );
        assert!(codes(&good).is_empty(), "got: {:?}", good.diagnostics);
    }

    #[test]
    fn ridl_105_query_returning_unit() {
        let bad = check_ridl(
            "app",
            &format!("{PRELUDE}interface I {{\n  query q(): () @[..50ms]\n}}\n"),
        );
        assert_eq!(codes(&bad), vec!["RIDL-105"]);

        let good = check_ridl(
            "app",
            &format!("{PRELUDE}interface I {{\n  query q(): Speed @[..50ms]\n}}\n"),
        );
        assert!(codes(&good).is_empty(), "got: {:?}", good.diagnostics);
    }

    #[test]
    fn ridl_106_timing_or_attr_block_on_fixed() {
        // The timing half is
        // `ridl_106_timing_on_fixed_and_ridl_103_strict_period_on_rpc`; this
        // is the attribute-block half, which stays `fixed`-only because a
        // command and a query do take an attribute block (their contracts).
        let attributed = check_ridl(
            "app",
            &format!("{PRELUDE}interface I {{\n  fixed v : Version [ persist ]\n}}\n"),
        );
        // `persist` has no registry row, so the key half is FORM-106.
        assert_eq!(codes(&attributed), vec!["RIDL-106", "FORM-106"]);
        assert!(
            attributed.diagnostics[0]
                .message
                .starts_with("an attribute block is not valid on `fixed`"),
            "got: {}",
            attributed.diagnostics[0].message,
        );

        let good = check_ridl(
            "app",
            &format!("{PRELUDE}interface I {{\n  fixed v : Version\n}}\n"),
        );
        assert!(codes(&good).is_empty(), "got: {:?}", good.diagnostics);
    }

    /// RIDL-401 and RIDL-402 each carry a secondary label pointing at the
    /// declaration the reader has to look at — the tombstone that retired the
    /// name, and the declaration that wins a duplicate.
    ///
    /// RIDL-140 is the house precedent ("`x` is first declared here"), and it
    /// was the only code in the namespace using one. Without the label a reader
    /// of "`speed` is already declared in this body" has to search the body to
    /// find out which `speed` survives, which is exactly the fact the checker
    /// already knows and was throwing away.
    #[test]
    fn evolution_codes_point_at_the_declaration_they_are_about() {
        for (name, source, label) in [
            (
                "RIDL-401",
                format!(
                    "{PRELUDE}interface I {{\n  reserved legacyTemp\n  \
                     signal legacyTemp : Speed @10ms\n}}\n"
                ),
                "`legacyTemp` is retired here",
            ),
            (
                "RIDL-402",
                format!(
                    "{PRELUDE}interface I {{\n  signal speed : Speed @10ms\n  \
                     signal speed : Speed @10ms\n}}\n"
                ),
                "`speed` is declared here, and this is the one that is kept",
            ),
            (
                "RIDL-401, service inline shape",
                format!(
                    "{PRELUDE}service Svc {{\n  reserved legacyTemp\n  \
                     signal legacyTemp : Speed @10ms\n}}\n"
                ),
                "`legacyTemp` is retired here",
            ),
            // Three declarations, not two. Two cannot distinguish "the label
            // points at the first" from "the label points at the previous
            // one": the map this reads was a `HashSet`, whose `insert` keeps
            // the existing entry, and `HashMap::insert` replaces it — so the
            // third declaration's label pointed at the *second*, which is
            // itself dropped, while the label claimed it was the one kept.
            (
                "RIDL-402, three declarations",
                format!(
                    "{PRELUDE}interface I {{\n  signal speed : Speed @10ms\n  \
                     signal speed : Speed @20ms\n  signal speed : Speed @30ms\n}}\n"
                ),
                "`speed` is declared here, and this is the one that is kept",
            ),
            // Two tombstones for one name: RIDL-401's label must stay on the
            // first, for the same reason.
            (
                "RIDL-401, two tombstones",
                format!(
                    "{PRELUDE}interface I {{\n  reserved legacyTemp\n  \
                     reserved legacyTemp\n  signal legacyTemp : Speed @10ms\n}}\n"
                ),
                "`legacyTemp` is retired here",
            ),
            // Both first-wins shapes again, inside a service's inline shape.
            // `lower_service_inline` is a hand-copied twin of the `interface`
            // loop, and the interface rows above cover neither of its two maps:
            // reverting either map in the twin alone left the whole workspace
            // green. The twin is where a later edit diverges unnoticed — #174
            // found a second instance of one bug two blocks below the first —
            // so each shape is provoked from both stores.
            (
                "RIDL-402, three declarations, service inline shape",
                format!(
                    "{PRELUDE}service Svc {{\n  signal speed : Speed @10ms\n  \
                     signal speed : Speed @20ms\n  signal speed : Speed @30ms\n}}\n"
                ),
                "`speed` is declared here, and this is the one that is kept",
            ),
            (
                "RIDL-401, two tombstones, service inline shape",
                format!(
                    "{PRELUDE}service Svc {{\n  reserved legacyTemp\n  \
                     reserved legacyTemp\n  signal legacyTemp : Speed @10ms\n}}\n"
                ),
                "`legacyTemp` is retired here",
            ),
        ] {
            let checked = check_ridl("app", &source);
            let checked = without_missing_docs(checked);
            assert!(
                !checked.diagnostics.is_empty(),
                "{name} must draw a diagnostic",
            );
            // *Every* diagnostic of the run is checked, not the first: with
            // three declarations of one name there are two RIDL-402s, and it
            // was the second one whose label was wrong.
            for diagnostic in &checked.diagnostics {
                // The two-tombstone rows also draw TYPL-211, which has its
                // own label and its own test.
                if diagnostic.code == DiagCode::TYPL_211 {
                    continue;
                }
                assert_eq!(
                    diagnostic.labels.len(),
                    1,
                    "{name} must carry one secondary label: {diagnostic:?}",
                );
                assert_eq!(diagnostic.labels[0].message, label, "{name}");
                // The label points at the *other* declaration, not back at the
                // primary span — a label on the same range says nothing.
                assert_ne!(
                    diagnostic.labels[0].span.range, diagnostic.primary.range,
                    "{name}: the label must point somewhere else",
                );
                let at = usize::from(diagnostic.labels[0].span.range.start());
                let earlier = &source[at..];
                assert!(
                    earlier.starts_with("legacyTemp") || earlier.starts_with("speed"),
                    "{name}: the label lands on the name it talks about, got `{}`",
                    &earlier[..earlier.len().min(20)],
                );
                // And it lands on the FIRST declaration of that name — the one
                // lowering keeps — so the name must not appear as a whole word
                // anywhere before it. Whole-word, not `contains`: a `reserved`
                // entry ends its line, so a space-delimited probe would miss
                // the two-tombstone case and the assertion would be vacuous
                // there.
                let bare: String = earlier
                    .chars()
                    .take_while(|c| c.is_alphanumeric() || *c == '_')
                    .collect();
                let earlier_mentions = source[..at]
                    .split(|c: char| !(c.is_alphanumeric() || c == '_'))
                    .filter(|word| *word == bare)
                    .count();
                assert_eq!(
                    earlier_mentions, 0,
                    "{name}: the label must point at the first declaration of `{bare}`, \
                     and {earlier_mentions} mention(s) already stand before it",
                );
            }
        }
    }

    /// TYPL-211 on an interface and on a service's inline shape: the second
    /// entry holds an ordinal of its own, so the next interaction is at 3.
    #[test]
    fn a_duplicate_reserved_entry_of_an_interface_is_typl_211() {
        for (body, entry) in [("reserved old", "old"), ("reserved 3", "3")] {
            for head in ["interface I", "service Svc"] {
                let source = format!(
                    "{PRELUDE}{head} {{\n  {body}\n  {body}\n  signal speed : Speed @10ms\n}}\n"
                );
                let checked = without_missing_docs(check_ridl("app", &source));
                assert_eq!(codes(&checked), vec!["TYPL-211"], "{source}");
                let warning = &checked.diagnostics[0];
                assert_eq!(warning.severity, Severity::Warning);
                assert_eq!(
                    warning.message,
                    format!(
                        "duplicate `reserved` entry `{entry}`: the second entry holds an ordinal \
                         of its own"
                    ),
                );
                assert_eq!(
                    usize::from(warning.primary.range.start()),
                    source.rfind(body).unwrap(),
                    "the warning is at the second entry: {source}",
                );
                assert_eq!(warning.labels.len(), 1);
                assert_eq!(
                    warning.labels[0].message,
                    format!("`{entry}` is first reserved here")
                );
                assert_eq!(
                    usize::from(warning.labels[0].span.range.start()),
                    source.find(body).unwrap() + "reserved ".len(),
                    "the label is at the first entry: {source}",
                );
                let shape = checked.ir.shapes().next().expect("one body");
                let ordinals: Vec<u32> = shape
                    .interface
                    .interactions
                    .iter()
                    .map(|decl| decl.ordinal)
                    .collect();
                assert_eq!(ordinals, vec![1, 2, 3], "{source}");
            }
        }
    }

    /// The three-duplicate probe, kept as its own test because it is the shape
    /// the two-duplicate fixture cannot see: the label must name the
    /// declaration that survives lowering, and with three `signal speed` the
    /// survivor is the first while the previous-declaration answer is the
    /// second — itself dropped.
    #[test]
    fn a_third_duplicate_still_points_at_the_declaration_that_is_kept() {
        let source = format!(
            "{PRELUDE}interface I {{\n  signal speed : Speed @10ms\n  \
             signal speed : Speed @20ms\n  signal speed : Speed @30ms\n}}\n"
        );
        let checked = check_ridl("app", &source);
        assert_eq!(codes(&checked), vec!["RIDL-402", "RIDL-402"]);

        // One interaction survives, at ordinal 1 — the first declaration.
        assert_eq!(interface_walk(&checked), [("speed", 1)]);

        // Both labels point at that same first declaration, which is the only
        // `signal speed` with no earlier one.
        let first = checked.diagnostics[0].labels[0].span.range;
        assert_eq!(checked.diagnostics[1].labels[0].span.range, first);
        assert_eq!(
            source[..usize::from(first.start())]
                .matches("signal speed")
                .count(),
            0,
            "the label is on the first `signal speed`",
        );
        assert!(
            checked.diagnostics[1].primary.range.start() > first.start(),
            "the second RIDL-402 is raised after it",
        );
    }

    /// RIDL-107 is raised once, by the parser, and the checker adds nothing on
    /// top of it.
    ///
    /// It used to be raised twice for every stray declaration: the parser drew
    /// a FORM-102 "unexpected token in an interface body" and the checker then
    /// coded the recovered node RIDL-107, so one mistake produced two
    /// diagnostics at the same span whose messages contradicted each other.
    /// Asserting *both* halves is what pins that: the parse-side count alone
    /// would pass if the checker started re-reporting, and the checker-side
    /// silence alone would pass if the parser went back to FORM-102.
    #[test]
    fn ridl_107_is_raised_once_by_the_parser() {
        for (shape, source) in [
            (
                "an interface",
                format!("{PRELUDE}interface I {{\n  type X: m\n  signal s : Speed @10ms\n}}\n"),
            ),
            (
                "an interface, composite",
                format!("{PRELUDE}interface I {{\n  struct S {{ a: Speed }}\n}}\n"),
            ),
            (
                "a service inline shape",
                format!("{PRELUDE}service Svc {{\n  type X: m\n  signal s : Speed @10ms\n}}\n"),
            ),
        ] {
            let parsed = ridl_syntax::parse(&source, ridl_syntax::Profile::Ridl);
            let raised: Vec<&str> = parsed.errors().iter().map(|error| error.code).collect();
            assert_eq!(raised, vec!["RIDL-107"], "{shape}: {:?}", parsed.errors());
            let message = &parsed.errors()[0].message;
            assert!(
                message.contains("move the declaration to package level"),
                "{shape}: the message must say where the declaration goes: {message}",
            );

            let checked = check_ridl("app", &source);
            assert!(
                !codes(&checked).contains(&"RIDL-107"),
                "{shape}: the checker must not re-report the parser's code: {:?}",
                checked.diagnostics,
            );
        }
    }

    #[test]
    fn interface_members_survive_an_in_body_composite_declaration() {
        // The T5 review fix: the in-body recovery is brace-aware, so a
        // composite declaration's own `}` (and an enum's commas) never close
        // the interface — the members after it keep their place and their
        // ordinals, and each stray declaration draws its own RIDL-107.
        let text = format!(
            "{PRELUDE}interface I {{\n  struct Extra {{ a: Speed }}\n  signal s : Speed @10ms\n  enum Mode {{ A, B }}\n  event e : Speed\n}}\n"
        );
        let checked = check_ridl("app", &text);
        // The two in-body composites are the parser's RIDL-107 (see
        // `ridl_107_is_raised_once_by_the_parser`), so the only checker
        // diagnostic left here is RIDL-100 for the untimed `event e`.
        assert_eq!(codes(&checked), vec!["RIDL-100"]);
        assert_eq!(
            ridl_syntax::parse(&text, ridl_syntax::Profile::Ridl)
                .errors()
                .iter()
                .map(|error| error.code)
                .collect::<Vec<_>>(),
            vec!["RIDL-107", "RIDL-107"],
            "each stray declaration draws its own code",
        );

        assert_eq!(interface_walk(&checked), [("s", 1), ("e", 2)]);
    }

    #[test]
    fn unclosed_interface_keeps_the_following_declarations() {
        // The T5 review fix, second manifestation: a genuinely unclosed `{`
        // reports FORM-103 at parse and hands the following declarations —
        // brace-carrying ones included — back to the package level, so their
        // symbols stay and nothing cascades.
        let mut db = RidlDatabase::default();
        let std = std_package(&mut db);
        let pkg = ridl_package(
            &db,
            "app",
            "package app\ntype Speed: km/h [0.0..300.0 step 0.5]\ninterface I {\n  signal s : Speed @10ms\n\ntype After : integer [0..1]\n\nstruct Uses { f: After }\n",
        );
        let ws = Workspace::new(&db, vec![pkg], BTreeMap::new());
        let resolution = resolve_package(&db, ws, pkg, std);
        assert!(resolution.symbols.contains_key("After"), "`After` survives");
        assert!(resolution.symbols.contains_key("Uses"), "`Uses` survives");
        let checked = check_package(&db, ws, pkg, std);
        assert!(codes(&checked).is_empty(), "got: {:?}", checked.diagnostics);
    }

    #[test]
    fn ridl_109_signal_payload_without_derivable_init() {
        // `string [11..17]` has no derivable init (len_min > 0, typl §5.8).
        let bad = check_ridl(
            "app",
            &format!(
                "{PRELUDE}type Plate: string [11..17]\ninterface I {{\n  signal plate : Plate @10ms\n}}\n"
            ),
        );
        assert!(
            codes(&bad).contains(&"RIDL-109"),
            "got: {:?}",
            bad.diagnostics
        );
        let ridl_109 = bad
            .diagnostics
            .iter()
            .find(|diagnostic| diagnostic.code.as_str() == "RIDL-109")
            .expect("checked above");
        assert_eq!(ridl_109.severity, Severity::Error);

        // A conforming `= value` override satisfies §4.4 — no RIDL-109/110.
        let good = check_ridl(
            "app",
            &format!(
                "{PRELUDE}type Plate: string [11..17]\ninterface I {{\n  signal plate : Plate = \"AAAAAAAAAAA\" @10ms\n}}\n"
            ),
        );
        assert!(
            !codes(&good).contains(&"RIDL-109"),
            "got: {:?}",
            good.diagnostics
        );
        assert!(
            !codes(&good).contains(&"RIDL-110"),
            "got: {:?}",
            good.diagnostics
        );
    }

    #[test]
    fn ridl_110_signal_init_names_each_failed_match_clause() {
        for (clauses, expected) in [
            (
                "matches CAPITAL",
                vec!["init string `abc` does not match the type's `matches` pattern CAPITAL"],
            ),
            (
                "matches /.*[0-9].*/ matches CAPITAL",
                vec![
                    "init string `abc` does not match the type's `matches` pattern /.*[0-9].*/",
                    "init string `abc` does not match the type's `matches` pattern CAPITAL",
                ],
            ),
        ] {
            let text = format!(
                "package app\nconst CAPITAL = /.*[A-Z].*/\ntype T : string [0..8 {clauses}] = \"1A\"\ninterface I {{\n  signal s : T = \"abc\" @10ms\n}}\n",
            );
            let checked = check_ridl("app", &text);
            assert_eq!(codes(&checked), vec!["RIDL-110"; expected.len()]);
            assert_eq!(messages(&checked), expected);
            for diagnostic in checked
                .diagnostics
                .iter()
                .filter(|d| d.code == DiagCode::RIDL_110)
            {
                assert_eq!(primary_text(&text, diagnostic), "\"abc\"");
            }
        }
    }

    #[test]
    fn ridl_110_signal_init_override_violating_the_payload_constraints() {
        let bad = check_ridl(
            "app",
            &format!("{PRELUDE}interface I {{\n  signal s : Speed = 400.0 @10ms\n}}\n"),
        );
        assert_eq!(codes(&bad), vec!["RIDL-110"]);
        assert!(
            bad.diagnostics[0]
                .message
                .contains("outside the declared range"),
            "got: {}",
            bad.diagnostics[0].message,
        );

        // A SCREAMING_SNAKE constant reference resolves through the typl const
        // chain and validates in range.
        let good = check_ridl(
            "app",
            &format!(
                "{PRELUDE}const CRUISE = 120.0\ninterface I {{\n  signal s : Speed = CRUISE @10ms\n}}\n"
            ),
        );
        assert!(codes(&good).is_empty(), "got: {:?}", good.diagnostics);

        let bad_const = check_ridl(
            "app",
            &format!(
                "{PRELUDE}const OVER = 400.0\ninterface I {{\n  signal s : Speed = OVER @10ms\n}}\n"
            ),
        );
        assert_eq!(codes(&bad_const), vec!["RIDL-110"]);
    }

    #[test]
    fn ridl_201_stream_payload_on_signal_or_event() {
        let checked = check_ridl(
            "app",
            &format!("{PRELUDE}interface I {{\n  signal s : <Speed>\n  event e : <Speed>\n}}\n"),
        );
        // Both are untimed, so each draws RIDL-100 (default applied) when it
        // lowers, before the stream payloads draw RIDL-201.
        assert_eq!(
            codes(&checked),
            vec!["RIDL-100", "RIDL-100", "RIDL-201", "RIDL-201"],
        );
    }

    #[test]
    fn ridl_202_stream_element_not_a_named_type() {
        let bad = check_ridl(
            "app",
            &format!("{PRELUDE}interface I {{\n  query q(): <integer> @[..50ms]\n}}\n"),
        );
        assert_eq!(codes(&bad), vec!["RIDL-202"]);

        // Named elements and the raw `string`/`bytes` exception are legal
        // (ridl §12.2).
        let good = check_ridl(
            "app",
            &format!(
                "{PRELUDE}interface I {{\n  query named(): <Speed> @[..50ms]\n  query raw(): <string> @[..50ms]\n}}\n"
            ),
        );
        assert!(codes(&good).is_empty(), "got: {:?}", good.diagnostics);
    }

    #[test]
    fn ridl_301_contracts_on_signal_event_fixed() {
        let on_signal = check_ridl(
            "app",
            &format!("{PRELUDE}interface I {{\n  signal s : Speed @10ms [ require s > 0.0 ]\n}}\n"),
        );
        assert_eq!(codes(&on_signal), vec!["RIDL-301"]);

        let on_event = check_ridl(
            "app",
            &format!("{PRELUDE}interface I {{\n  event e : Speed [ ensure x > 0.0 ]\n}}\n"),
        );
        // The untimed event also draws RIDL-100 (default applied).
        assert_eq!(codes(&on_event), vec!["RIDL-301", "RIDL-100"]);

        // On a `fixed` the block itself is already RIDL-106; the predicate
        // additionally draws RIDL-301 (ridl §16.3 lists `fixed`).
        let on_fixed = check_ridl(
            "app",
            &format!("{PRELUDE}interface I {{\n  fixed v : Version [ require x > 0.0 ]\n}}\n"),
        );
        assert_eq!(codes(&on_fixed), vec!["RIDL-106", "RIDL-301"]);

        // `require` on command/query and `ensure` on query are the legal
        // homes (ridl §13).
        let good = check_ridl(
            "app",
            &format!(
                "{PRELUDE}interface I {{\n  command c(p: Speed) [ require p > 0.0 ] @[..50ms]\n  query q(w: Speed): Speed [ require w > 0.0\n    ensure result >= 0.0 ] @[..50ms]\n}}\n"
            ),
        );
        assert!(codes(&good).is_empty(), "got: {:?}", good.diagnostics);
    }

    #[test]
    fn ridl_302_ensure_on_command() {
        let checked = check_ridl(
            "app",
            &format!("{PRELUDE}interface I {{\n  command c() [ ensure x > 0.0 ] @[..50ms]\n}}\n"),
        );
        assert_eq!(codes(&checked), vec!["RIDL-302"]);
    }

    /// A vocabulary rich enough for the contract cases: the `PRELUDE` speed
    /// type plus a second named numeric type, an enum, and a constant.
    const CONTRACT_PRELUDE: &str = "package app\n\
type Speed  : km/h [0.0..300.0 step 0.5]\n\
type Torque : N.m  [0.0..900.0 step 0.5]\n\
type Count  : integer [0..1000]\n\
type Ratio  : float [0.0..1.0 step 0.1]\n\
const MAX_SPEED : Speed = 250.0\n\
const MAX_COUNT : Count = 500\n\
enum GearPosition {\n  PARK  = 0\n  DRIVE = 1\n}\n";

    /// The expr-core §8 boundary, end to end through the package checker, each
    /// row pinned by the **rule that fires** and the source it fires on.
    ///
    /// RIDL-306 covers the whole boundary with one code, so `codes ==
    /// ["RIDL-306"]` is satisfied by any rule at all rejecting the row — the
    /// wrong one included. The `expr.rs` counterpart of this test carries the
    /// worked demonstration; the same reasoning applies here, over the checker
    /// that assembles the scope rather than over the typing rules alone.
    #[test]
    fn ridl_306_expression_outside_the_guaranteed_subset() {
        // `(name, body, message fragment, the source the span must cover)`.
        for (name, body, fragment, offending) in [
            (
                "unknown reference",
                "command c(p: Speed) [ require unknownName > 0 ] @[..50ms]",
                "`unknownName` does not resolve here",
                "unknownName",
            ),
            (
                "cross-domain arithmetic",
                "command c(speed: Speed, window: Duration) [ require speed + window > 0 ] @[..50ms]",
                "`+` over a duration",
                "speed + window",
            ),
            (
                "cross-named-type arithmetic",
                "command c(speed: Speed, torque: Torque) [ require speed + torque > 0.0 ] @[..50ms]",
                "`+` requires numeric operands of one type",
                "speed + torque",
            ),
            (
                "non-boolean root",
                "command c(p: Speed) [ require 3 ] @[..50ms]",
                "not a predicate",
                "3",
            ),
            (
                "signal read in an ensure",
                "query q(): Speed [ ensure currentSpeed >= 0.0 ] @[..50ms]",
                "`currentSpeed` does not resolve here",
                "currentSpeed",
            ),
            (
                "a qualified member chain",
                "command c(position: GearPosition) [ require position != app.GearPosition.PARK ] @[..50ms]",
                "`.GearPosition` names a type, not a member",
                "app.GearPosition",
            ),
            (
                "`result` in a require",
                "query q(): Speed [ require result >= 0.0 ] @[..50ms]",
                "`result` is not in scope here",
                "result",
            ),
            (
                "struct-field access",
                "query q(n: Count): Speed [ require n.severity >= 4\n    ensure result >= 0.0 ] @[..50ms]",
                "the guaranteed subset admits field access on a tuple-typed `result` only",
                "n.severity",
            ),
            (
                "`%` over a float-backed operand",
                "query q(n: Count): Speed [ require n % 0.5 == 0.0\n    ensure result >= 0.0 ] @[..50ms]",
                "`%` requires integer-backed operands",
                "n % 0.5",
            ),
            (
                "duration arithmetic",
                "query q(w: Duration): Speed [ require w + 10ms < 1s\n    ensure result >= 0.0 ] @[..50ms]",
                "`+` over a duration",
                "w + 10ms",
            ),
        ] {
            let source = format!(
                "{CONTRACT_PRELUDE}interface I {{\n  signal currentSpeed : Speed @10ms\n  {body}\n}}\n"
            );
            let checked = check_ridl("app", &source);
            assert_eq!(
                codes(&checked),
                vec!["RIDL-306"],
                "{name}: {:?}",
                checked.diagnostics
            );
            let diagnostic = &checked.diagnostics[0];
            assert!(
                diagnostic.message.contains(fragment),
                "{name} must be rejected by the rule that says `{fragment}`, got: {}",
                diagnostic.message,
            );
            let range = diagnostic.primary.range;
            assert_eq!(
                &source[usize::from(range.start())..usize::from(range.end())],
                offending,
                "{name}: the span must cover the form the rule rejected",
            );
        }
    }

    #[test]
    fn constants_unify_nominally_by_their_declared_type() {
        // A constant carries its declared type, so a cross-named-type
        // comparison against it is as much an error as any other
        // (expr-core §5.2 — two named types never unify; typl §5.7).
        for (name, body, both) in [
            (
                "float-backed named type against a `Speed` constant",
                "command c(t: Torque) [ require t < MAX_SPEED ] @[..50ms]",
                ["`app.Torque`", "`app.Speed`"],
            ),
            (
                "integer-backed named type against a `Speed` parameter",
                "command c(s: Speed) [ require s < MAX_COUNT ] @[..50ms]",
                ["`app.Speed`", "`app.Count`"],
            ),
        ] {
            let checked = check_ridl(
                "app",
                &format!("{CONTRACT_PRELUDE}interface I {{\n  {body}\n}}\n"),
            );
            assert_eq!(
                codes(&checked),
                vec!["RIDL-306"],
                "{name}: {:?}",
                checked.diagnostics
            );
            // The rule is nominal unification, and the evidence is that the
            // message names *both* types: "requires operands of one ordered
            // domain, found X and Y". A message naming one of them would be
            // some other rule reaching the same code.
            let message = &checked.diagnostics[0].message;
            assert!(
                message.contains("`<` requires operands of one ordered domain"),
                "{name}: {message}",
            );
            for named in both {
                assert!(
                    message.contains(named),
                    "{name}: the message must name {named}: {message}",
                );
            }
        }

        // The expr-core §9 walk of `require max <= MAX_SPEED`: a `Speed`
        // parameter against a `Speed` constant, ordered over one named type.
        let checked = check_ridl(
            "app",
            &format!(
                "{CONTRACT_PRELUDE}interface I {{\n  command c(max: Speed) [ require max <= MAX_SPEED ] @[..50ms]\n}}\n"
            ),
        );
        assert!(codes(&checked).is_empty(), "got: {:?}", checked.diagnostics);
    }

    #[test]
    fn remainder_reads_the_operand_backing_not_the_literal_spelling() {
        // `%` is integer-backed only (expr-core §5.3). The rule is about the
        // operands' declared types, so a float-backed named type is rejected
        // even where every literal in sight is written as an integer.
        for (name, body) in [
            (
                "two float-backed named types",
                "command c(a: Speed, b: Speed) [ require a % b == 0.0 ] @[..50ms]",
            ),
            (
                "a float-backed constant",
                "command c(a: Speed) [ require a % MAX_SPEED == 0.0 ] @[..50ms]",
            ),
            (
                "a bare float-backed type",
                "command c(a: Ratio, b: Ratio) [ require a % b == 0.0 ] @[..50ms]",
            ),
            (
                "an integer-backed type against a float literal",
                "command c(a: Count) [ require a % 0.5 == 0 ] @[..50ms]",
            ),
        ] {
            let checked = check_ridl(
                "app",
                &format!("{CONTRACT_PRELUDE}interface I {{\n  {body}\n}}\n"),
            );
            assert_eq!(
                codes(&checked),
                vec!["RIDL-306"],
                "{name}: {:?}",
                checked.diagnostics
            );
            // It must be the `%` backing rule that fires. Every row here is
            // well-formed apart from the backing, so any other RIDL-306 rule
            // reaching this code would be reporting the wrong thing.
            assert!(
                checked.diagnostics[0]
                    .message
                    .contains("`%` requires integer-backed operands"),
                "{name}: {}",
                checked.diagnostics[0].message,
            );
        }

        // Integer-backed operands, named and literal, are the legal form.
        let checked = check_ridl(
            "app",
            &format!(
                "{CONTRACT_PRELUDE}interface I {{\n  command c(a: Count, b: Count) [\n    require a % b == 0\n    require a % MAX_COUNT == 0\n  ] @[..50ms]\n}}\n"
            ),
        );
        assert!(codes(&checked).is_empty(), "got: {:?}", checked.diagnostics);
    }

    #[test]
    fn ridl_306_unknown_enum_member() {
        // An unknown member is as broken a reference as an unknown identifier:
        // the observers and the property runner have no value to
        // bind to it.
        let checked = check_ridl(
            "app",
            &format!(
                "{CONTRACT_PRELUDE}interface I {{\n  command c(p: GearPosition) [ require p != GearPosition.TYPO ] @[..50ms]\n}}\n"
            ),
        );
        assert_eq!(codes(&checked), vec!["RIDL-306"]);
        assert!(
            checked.diagnostics[0].message.contains("TYPO"),
            "the message names the member: {}",
            checked.diagnostics[0].message
        );

        // A declared member is accepted.
        let good = check_ridl(
            "app",
            &format!(
                "{CONTRACT_PRELUDE}interface I {{\n  command c(p: GearPosition) [ require p != GearPosition.PARK ] @[..50ms]\n}}\n"
            ),
        );
        assert!(codes(&good).is_empty(), "got: {:?}", good.diagnostics);
    }

    #[test]
    fn out_of_domain_parameter_reports_its_type_not_its_resolution() {
        // `l` IS a parameter — what is outside the subset is its type — so the
        // message must name the declared form (expr-core §8).
        let checked = check_ridl(
            "app",
            &format!(
                "{CONTRACT_PRELUDE}interface I {{\n  command c(l: Label) [ require l == \"x\" ] @[..50ms]\n}}\n"
            ),
        );
        assert!(
            codes(&checked).iter().all(|code| *code == "RIDL-306"),
            "got: {:?}",
            checked.diagnostics
        );
        let message = &checked.diagnostics[0].message;
        assert!(
            message.contains("parameter") && message.contains("ridl.std.Label"),
            "the message names the parameter and its type: {message}"
        );
        assert!(
            !message.contains("does not resolve"),
            "the parameter resolves; its type is the problem: {message}"
        );
    }

    #[test]
    fn contract_literal_binary64_range_is_checked_in_source() {
        let max =
            num_bigint::BigInt::parse_bytes(format!("{:.0}", f64::MAX).as_bytes(), 10).unwrap();
        let outside = &max + num_bigint::BigInt::from(1);
        assert_eq!(outside.to_string().len(), 309);
        for clause in ["require x", "ensure result"] {
            for (literal, refused) in [(&outside, true), (&max, false)] {
                let source = format!(
                    "package app\n/// A rate.\ntype Rate: float [0.0..1.0 step 0.1]\n/// Contract bounds.\ninterface I {{\n  /// Read the rate.\n  query q(x: Rate): Rate [ {clause} > {literal}.0 ] @[..50ms]\n}}\n"
                );
                let checked = check_ridl("app", &source);
                assert_eq!(
                    codes(&checked),
                    if refused { vec!["RIDL-306"] } else { vec![] },
                    "{clause}: {:?}",
                    checked.diagnostics
                );
                assert_eq!(
                    checked.diagnostics.len(),
                    usize::from(refused),
                    "{:?}",
                    checked.diagnostics
                );
                for diagnostic in &checked.diagnostics {
                    let range = diagnostic.primary.range;
                    let start = usize::from(range.start());
                    let end = usize::from(range.end());
                    assert_eq!(
                        &source[start..end],
                        format!("{literal}.0"),
                        "{diagnostic:?}"
                    );
                }
            }
        }
    }

    #[test]
    fn respelling_a_literal_does_not_change_contract_source() {
        // A respelled literal is the same exact rational (expr-core §7), so it
        // must not read as a contract edit in `ridl diff`.
        let sources = |literal: &str| {
            let checked = check_ridl(
                "app",
                &format!(
                    "{CONTRACT_PRELUDE}interface I {{\n  query q(): Speed [ ensure result >= {literal} ] @[..50ms]\n}}\n"
                ),
            );
            assert!(codes(&checked).is_empty(), "got: {:?}", checked.diagnostics);
            query_def(&checked, "q").contracts[0].source.clone()
        };
        assert_eq!(sources("0.0"), "result >= 0.0");
        assert_eq!(sources("0.00"), sources("0.0"));
        assert_eq!(
            sources("250.0"),
            "result >= 250.0",
            "a whole float keeps its form"
        );
        assert_eq!(sources("1.50"), "result >= 1.5");
    }

    #[test]
    fn an_imported_constant_carries_the_type_of_its_own_package() {
        // The constant's type is resolved in the package that declares it, so
        // the checked package does not have to import `Speed` to compare a
        // `Speed` value against `MAX_SPEED`.
        let mut db = RidlDatabase::default();
        let std = std_package(&mut db);
        let common = package(
            &db,
            "veh.common",
            "package veh.common\n\
type Speed : km/h [0.0..300.0 step 0.5]\n\
type Torque : N.m [0.0..900.0 step 0.5]\n\
const MAX_SPEED : Speed = 250.0\n",
        );
        let cluster = ridl_package(
            &db,
            "veh.cluster",
            "package veh.cluster\n\
import veh.common.Speed\n\
import veh.common.Torque\n\
import veh.common.MAX_SPEED\n\
interface I {\n\
  command ok(s: Speed) [ require s <= MAX_SPEED ] @[..50ms]\n\
  command bad(t: Torque) [ require t <= MAX_SPEED ] @[..50ms]\n\
}\n",
        );
        let ws = Workspace::new(&db, vec![cluster, common], BTreeMap::new());
        let checked = check_package(&db, ws, cluster, std);
        assert_eq!(
            codes(&checked),
            vec!["RIDL-306"],
            "only the `Torque` comparison is a type error: {:?}",
            checked.diagnostics
        );
        assert!(
            checked.diagnostics[0].message.contains("veh.common.Torque")
                && checked.diagnostics[0].message.contains("veh.common.Speed"),
            "the message names both named types: {}",
            checked.diagnostics[0].message
        );
    }

    /// A source whose one command carries `require {clause}`, after the
    /// constants in `consts`.
    fn bare_constant_source(consts: &str, clause: &str) -> String {
        format!(
            "package app\n\
type Count : integer [0..100]\n\
type Ratio : float [0.0..100.0 step 0.5]\n\
type Speed : km/h [0.0..300.0 step 0.5]\n\
{consts}\n\
interface I {{\n  command c(x: Count, f: Ratio, v: Speed) [ require {clause} ] @[..50ms]\n}}\n"
        )
    }

    const BARE_CONSTANTS: &str = "const K : integer = 10\n\
const L : float = 2.5\n\
const M : integer = 3\n\
const PLAIN = 3\n\
const CHAIN = K\n\
const TYPED_CHAIN : integer = K\n\
const T : string = \"a\"";

    #[test]
    fn a_bare_integer_or_float_constant_is_in_the_numeric_domain() {
        for clause in [
            "K > 5 && x > 0",
            "K == 10",
            "K + 1 > K % 3",
            "-K < 0",
            "L > 1.0 && L < 3",
            "K < M",
            "K < PLAIN",
            "K < CHAIN",
            "K < TYPED_CHAIN",
            // The `int64` rule needs a value with a named type (expr-core §5.3).
            "K < 99999999999999999999",
        ] {
            let checked = check_ridl("app", &bare_constant_source(BARE_CONSTANTS, clause));
            assert!(
                codes(&checked).is_empty(),
                "{clause}: {:?}",
                checked.diagnostics
            );
        }
    }

    #[test]
    fn a_bare_constant_does_not_unify_with_another_type() {
        for (clause, found) in [
            ("x < K", "`app.Count` and `integer`"),
            ("x + K > 0", "`app.Count` and `integer`"),
            ("v < K", "`app.Speed` and `integer`"),
            ("f < L", "`app.Ratio` and `float`"),
            ("x < CHAIN", "`app.Count` and `integer`"),
            ("x < TYPED_CHAIN", "`app.Count` and `integer`"),
            ("K < L", "`integer` and `float`"),
            ("x > K + 1", "`app.Count` and `integer`"),
            ("L % 2 == 0", "`float` and a numeric literal"),
            // A string constant stays outside the subset.
            ("T == T", "constant of type `string`"),
        ] {
            let checked = check_ridl("app", &bare_constant_source(BARE_CONSTANTS, clause));
            assert!(
                !checked.diagnostics.is_empty()
                    && codes(&checked).iter().all(|code| *code == "RIDL-306"),
                "{clause}: {:?}",
                checked.diagnostics
            );
            let message = &checked.diagnostics[0].message;
            assert!(message.contains(found), "{clause}: {message}");
        }
    }

    /// `require K > 5` after `consts` draws RIDL-306 for the type of `K`.
    fn assert_constant_refused(consts: &str, declared: &str) {
        let checked = check_ridl("app", &bare_constant_source(consts, "K > 5"));
        assert_eq!(
            codes(&checked),
            vec!["TYPL-108", "RIDL-306"],
            "{:?}",
            checked.diagnostics
        );
        let message = messages(&checked)[1];
        let expected = format!("`K` is a constant of type `{declared}`");
        assert!(message.contains(&expected), "{message}");
    }

    #[test]
    fn a_contract_refuses_a_string_in_an_integer_constant() {
        assert_constant_refused("const K : integer = \"abc\"", "integer");
    }

    #[test]
    fn a_contract_refuses_a_string_in_a_float_constant() {
        assert_constant_refused("const K : float = \"abc\"", "float");
    }

    #[test]
    fn a_contract_refuses_a_boolean_in_an_integer_constant() {
        assert_constant_refused("const K : integer = true", "integer");
    }

    #[test]
    fn a_contract_refuses_a_boolean_in_a_float_constant() {
        assert_constant_refused("const K : float = true", "float");
    }

    #[test]
    fn a_contract_refuses_a_regex_in_an_integer_constant() {
        assert_constant_refused("const K : integer = /a+/", "integer");
    }

    #[test]
    fn a_contract_refuses_a_string_constant_spelled_like_a_boolean() {
        for value in ["true", "false"] {
            let checked = check_ridl(
                "app",
                &format!(
                    "package app\nconst S = \"{value}\"\n\
                     interface I {{ command c() [ require S ] @[..50ms] }}\n"
                ),
            );
            assert_eq!(codes(&checked), vec!["RIDL-306"], "{value}");
        }
    }

    #[test]
    fn enum_constants_use_bound_names_and_are_empty_without_a_clause() {
        let constants_of = |header: &str, clause: &str| {
            let mut db = RidlDatabase::default();
            let std = std_package(&mut db);
            let root = package(
                &db,
                "root",
                "package root\nenum Mode { OFF = 0, ON = 1 }\nconst M : Mode = 1\nconst N = M\n",
            );
            let app = ridl_package(
                &db,
                "app",
                &format!("package app\n{header}interface I {{ command c() {clause} @[..50ms] }}\n"),
            );
            let ws = Workspace::new(&db, vec![root, app], BTreeMap::new());
            let checked = check_package(&db, ws, app, std);
            assert!(codes(&checked).is_empty(), "{:?}", checked.diagnostics);
            checked.enum_constants
        };
        let constants = |clause: &str| {
            constants_of(
                "import root.Mode as State\nimport root.M\nimport root.N as ALIAS\nimport root.N\nconst N = 7\nconst CHAIN = ALIAS\nconst LOCAL : State = 0\n",
                clause,
            )
        };
        assert_eq!(
            constants("[ require CHAIN == State.ON ]"),
            BTreeMap::from([
                ("ALIAS".into(), "root.Mode".into()),
                ("CHAIN".into(), "root.Mode".into()),
                ("LOCAL".into(), "root.Mode".into()),
                ("M".into(), "root.Mode".into()),
            ])
        );
        assert!(constants("").is_empty());
        // The constants keep their enum in a package that does not bind it.
        assert_eq!(
            constants_of("import root.M\nconst CHAIN = M\n", "[ require CHAIN == M ]"),
            BTreeMap::from([
                ("CHAIN".into(), "root.Mode".into()),
                ("M".into(), "root.Mode".into()),
            ])
        );
    }

    #[test]
    fn duration_constants_are_empty_without_a_clause() {
        let package = |clause: &str| {
            let checked = check_ridl(
                "app",
                &format!(
                    "package app\nconst D : Duration = 1000\nconst J = D\n\
                     interface I {{ command c() {clause} @[..50ms] }}\n"
                ),
            );
            assert!(codes(&checked).is_empty(), "{:?}", checked.diagnostics);
            Vec::from_iter(checked.duration_constants)
        };
        assert_eq!(package("[ require J > 1ms ]"), ["D", "J"]);
        assert!(package("").is_empty());
    }

    #[test]
    fn a_contract_refuses_a_string_constant_reference() {
        assert_constant_refused(
            "const T : string = \"a\"\n\
const K : integer = T",
            "integer",
        );
    }

    #[test]
    fn a_contract_refuses_an_unresolved_reference() {
        assert_constant_refused("const K : integer = MISSING", "integer");
    }

    #[test]
    fn a_contract_refuses_a_constant_cycle() {
        assert_constant_refused("const K : integer = K", "integer");
    }

    #[test]
    fn a_contract_refuses_a_fraction_in_an_integer_constant() {
        assert_constant_refused("const K : integer = 2.5", "integer");
    }

    /// `require {clause}` after `consts` draws no diagnostic.
    fn assert_boolean_constant_accepted(consts: &str, clause: &str) {
        let checked = check_ridl("app", &bare_constant_source(consts, clause));
        assert!(codes(&checked).is_empty(), "{:?}", checked.diagnostics);
    }

    const BOOLEAN_B: &str = "const B : boolean = true";

    #[test]
    fn a_boolean_constant_is_a_condition() {
        assert_boolean_constant_accepted(BOOLEAN_B, "B");
    }

    #[test]
    fn a_boolean_constant_can_be_negated() {
        assert_boolean_constant_accepted(BOOLEAN_B, "!B");
    }

    #[test]
    fn a_boolean_constant_is_an_operand_of_and() {
        assert_boolean_constant_accepted(BOOLEAN_B, "B && x > 0");
    }

    #[test]
    fn a_boolean_constant_is_an_operand_of_or() {
        assert_boolean_constant_accepted(BOOLEAN_B, "B || x > 0");
    }

    #[test]
    fn a_boolean_constant_can_be_compared_for_equality() {
        assert_boolean_constant_accepted(BOOLEAN_B, "B == true");
    }

    #[test]
    fn a_boolean_constant_can_be_compared_for_inequality() {
        assert_boolean_constant_accepted(BOOLEAN_B, "B != false");
    }

    #[test]
    fn a_boolean_constant_compares_with_an_untyped_one() {
        assert_boolean_constant_accepted("const B : boolean = true\nconst P = true", "B == P");
    }

    #[test]
    fn a_typed_chain_to_a_boolean_constant_is_boolean() {
        assert_boolean_constant_accepted("const B : boolean = true\nconst C : boolean = B", "C");
    }

    #[test]
    fn an_untyped_chain_to_a_boolean_constant_is_boolean() {
        assert_boolean_constant_accepted("const B : boolean = true\nconst C = B", "C");
    }

    #[test]
    fn a_boolean_constant_referencing_an_untyped_one_is_boolean() {
        assert_boolean_constant_accepted("const P = true\nconst C : boolean = P", "C");
    }

    #[test]
    fn a_boolean_constant_referencing_a_named_one_is_boolean() {
        assert_boolean_constant_accepted(
            "type Flag : boolean\nconst F : Flag = true\nconst C : boolean = F",
            "C",
        );
    }

    /// `source` draws no diagnostic, for the positions `require` on a command
    /// does not cover.
    fn assert_source_accepted(source: &str) {
        let checked = check_ridl("app", source);
        assert!(codes(&checked).is_empty(), "{:?}", checked.diagnostics);
    }

    #[test]
    fn a_boolean_constant_is_read_in_a_query_require_and_ensure() {
        assert_source_accepted(
            "package app\ntype Count : integer [0..100]\nconst B : boolean = true\n\
interface I {\n  query q(x: Count): Count [\n    require B\n    ensure B && result >= 0\n  ] @[..50ms]\n}\n",
        );
    }

    #[test]
    fn a_boolean_constant_is_read_in_an_inline_service() {
        assert_source_accepted(
            "package app\nconst B : boolean = true\n\
service S {\n  command c() [ require B ] @[..50ms]\n}\n",
        );
    }

    /// `require B` after `consts` draws TYPL-108 at the declaration and
    /// RIDL-306 because the value of the `boolean` constant is not a boolean.
    fn assert_boolean_constant_refused(consts: &str) {
        let checked = check_ridl("app", &bare_constant_source(consts, "B"));
        assert_eq!(
            codes(&checked),
            vec!["TYPL-108", "RIDL-306"],
            "{:?}",
            checked.diagnostics
        );
        assert_eq!(
            messages(&checked)[1],
            "`B` is a constant of type `boolean` whose value does not resolve to a boolean, \
so a contract expression cannot read it (expr-core §5.1)"
        );
    }

    #[test]
    fn a_contract_refuses_an_integer_in_a_boolean_constant() {
        assert_boolean_constant_refused("const B : boolean = 1");
    }

    #[test]
    fn a_contract_refuses_a_string_in_a_boolean_constant() {
        assert_boolean_constant_refused("const B : boolean = \"x\"");
    }

    #[test]
    fn a_contract_refuses_a_float_in_a_boolean_constant() {
        assert_boolean_constant_refused("const B : boolean = 2.5");
    }

    #[test]
    fn a_contract_refuses_a_regex_in_a_boolean_constant() {
        assert_boolean_constant_refused("const B : boolean = /a+/");
    }

    #[test]
    fn a_contract_refuses_a_boolean_chain_to_an_integer() {
        assert_boolean_constant_refused("const K = 1\nconst B : boolean = K");
    }

    #[test]
    fn a_contract_refuses_a_boolean_chain_to_a_string() {
        assert_boolean_constant_refused("const K : string = \"a\"\nconst B : boolean = K");
    }

    #[test]
    fn a_contract_refuses_an_unresolved_boolean_reference() {
        assert_boolean_constant_refused("const B : boolean = MISSING");
    }

    #[test]
    fn a_contract_refuses_a_boolean_constant_cycle() {
        assert_boolean_constant_refused("const B : boolean = B");
    }

    #[test]
    fn a_bare_boolean_tuple_field_is_not_reported_as_a_constant() {
        let checked = check_ridl(
            "app",
            "package app\ntype Count : integer [0..100]\n\
interface I {\n  query q(x: Count): (ok: boolean, n: Count) [ ensure result.ok ] @[..50ms]\n}\n",
        );
        let messages: Vec<&str> = checked
            .diagnostics
            .iter()
            .filter(|diagnostic| diagnostic.code.0 == "RIDL-306")
            .map(|diagnostic| diagnostic.message.as_str())
            .collect();
        assert_eq!(
            messages,
            vec![
                "`ok` is a tuple field of type `boolean`, which is outside the guaranteed subset \
— a contract expression types boolean, numeric, duration, enum, and tuple values (expr-core §5.1)"
            ]
        );
    }

    #[test]
    fn a_boolean_constant_with_another_value_is_refused_where_no_contract_reads_it() {
        let checked = check_ridl(
            "app",
            &bare_constant_source("const B : boolean = 1", "x > 0"),
        );
        assert_eq!(codes(&checked), ["TYPL-108"], "{:?}", checked.diagnostics);
    }

    #[test]
    fn an_imported_bare_constant_is_in_the_numeric_domain() {
        let mut db = RidlDatabase::default();
        let std = std_package(&mut db);
        let common = package(
            &db,
            "veh.common",
            "package veh.common\n\
const K : integer = 10\n\
const L : float = 2.5\n",
        );
        let cluster = ridl_package(
            &db,
            "veh.cluster",
            "package veh.cluster\n\
import veh.common.K\n\
import veh.common.L\n\
type Count : integer [0..100]\n\
const H = K\n\
interface I {\n\
  query q(x: Count): Count [ require K > 5 && L > 1.0 && H > 5 ensure result > 0 && K > 0 ] @[..50ms]\n\
}\n",
        );
        let ws = Workspace::new(&db, vec![cluster, common], BTreeMap::new());
        let checked = check_package(&db, ws, cluster, std);
        assert!(codes(&checked).is_empty(), "{:?}", checked.diagnostics);
    }

    #[test]
    fn ridl_305_ensure_that_never_reads_result() {
        let checked = check_ridl(
            "app",
            &format!(
                "{CONTRACT_PRELUDE}interface I {{\n  query q(window: Duration): Speed [ ensure window > 0ms ] @[..50ms]\n}}\n"
            ),
        );
        assert_eq!(codes(&checked), vec!["RIDL-305"]);
        assert_eq!(checked.diagnostics[0].severity, Severity::Warning);
    }

    #[test]
    fn the_duration_limit_does_not_apply_to_a_numeric_constant_in_a_clause() {
        let source = format!(
            "{CONTRACT_PRELUDE}const BIG = 9223372036854775807\n\
             interface I {{ query q(v : Count) : Count [ require v < BIG ] @[..1s] }}\n"
        );
        let checked = check_ridl("app", &source);
        assert!(codes(&checked).is_empty(), "{:?}", checked.diagnostics);
    }

    #[test]
    fn a_duration_constant_is_bounded_at_each_contract_read() {
        for (value, above) in [
            ("9223372036854775.807", false),
            ("9223372036854775.8071", true),
            ("9223372036854775807", true),
        ] {
            let source = format!(
                "package app\nconst BIG : Duration = {value}\nconst OTHER = BIG\n\
                 interface I {{ query q(w : Duration) : Duration [ require w < BIG\n ensure result < OTHER ] @[..1s] }}\n"
            );
            let checked = check_ridl("app", &source);
            let errors = spanned_codes(&checked, &source);
            if above {
                assert_eq!(
                    errors,
                    [("RIDL-306", "BIG"), ("RIDL-306", "OTHER")],
                    "{value}"
                );
                for diagnostic in checked
                    .diagnostics
                    .iter()
                    .filter(|d| d.severity == Severity::Error)
                {
                    assert!(diagnostic.message.contains("largest duration"));
                    assert!(
                        usize::from(diagnostic.primary.range.start())
                            > source.find("interface").unwrap()
                    );
                }
            } else {
                assert!(errors.is_empty(), "{errors:?}");
            }
        }
    }

    /// A duration literal in a contract has the same largest value as a timing
    /// bound, `i64::MAX` microseconds (ridl §2.1).
    #[test]
    fn ridl_306_duration_literal_above_the_largest_duration() {
        let source = |literal: &str| {
            format!(
                "{CONTRACT_PRELUDE}interface I {{\n  query q(window: Duration): Speed [ require window < {literal} ] @[..50ms]\n}}\n"
            )
        };
        let accepted = check_ridl("app", &source("9223372036854775807us"));
        assert!(codes(&accepted).is_empty(), "{:?}", accepted.diagnostics);
        let refused = check_ridl("app", &source("9223372036854775808us"));
        assert_eq!(codes(&refused), vec!["RIDL-306"]);
    }

    /// A refused duration literal has no type, so the comparison around it
    /// draws no second diagnostic, here a mismatch of `Speed` and a duration.
    #[test]
    fn ridl_306_oversized_duration_literal_is_reported_once() {
        let checked = check_ridl(
            "app",
            &format!(
                "{CONTRACT_PRELUDE}interface I {{\n  command c(speed: Speed) [ require speed < 9223372036854775808us ] @[..50ms]\n}}\n"
            ),
        );
        assert_eq!(
            codes(&checked),
            vec!["RIDL-306"],
            "{:?}",
            messages(&checked)
        );
        assert!(
            messages(&checked)[0].contains("largest duration"),
            "{:?}",
            messages(&checked)
        );
    }

    #[test]
    fn guaranteed_subset_forms_check_clean() {
        // The ridl §13 guaranteed forms, including the tuple-field access and
        // the enum-access form, over one interface.
        let checked = check_ridl(
            "app",
            &format!(
                "{CONTRACT_PRELUDE}interface I {{\n\
  signal currentSpeed : Speed @10ms\n\
  command setRange(min: Speed, max: Speed) [\n\
    require min < max\n\
    require max <= MAX_SPEED\n\
  ] @[..50ms]\n\
  command setGear(position: GearPosition) [\n\
    require position != GearPosition.PARK || currentSpeed == 0.0\n\
  ] @[..50ms]\n\
  query getAverageSpeed(window: Duration): Speed [\n\
    require window > 0ms\n\
    ensure result >= 0.0\n\
  ] @[..50ms]\n\
  query getRange(): (min: Speed, max: Speed) [\n\
    ensure result.min >= 0.0 && result.max <= MAX_SPEED\n\
  ] @[..50ms]\n\
  query stepsOf(n: Count): Count [\n\
    require n % 2 == 0\n\
    ensure result >= 0\n\
  ] @[..50ms]\n\
}}\n"
            ),
        );
        assert!(codes(&checked).is_empty(), "got: {:?}", checked.diagnostics);
    }

    #[test]
    fn contract_source_lowers_canonical_text() {
        // ADR-0008 decision 14: the IR carries the canonical rendering, not
        // the written spacing, so reformatting a file is not a contract edit.
        let checked = check_ridl(
            "app",
            &format!(
                "{CONTRACT_PRELUDE}interface I {{\n\
  query q(min: Speed, max: Speed): Speed [\n\
    require (min<max)&&(max<=MAX_SPEED)\n\
    ensure  result>=0.0\n\
  ] @[..50ms]\n\
}}\n"
            ),
        );
        assert!(codes(&checked).is_empty(), "got: {:?}", checked.diagnostics);
        let sources: Vec<&str> = query_def(&checked, "q")
            .contracts
            .iter()
            .map(|contract| contract.source.as_str())
            .collect();
        assert_eq!(sources, ["min < max && max <= MAX_SPEED", "result >= 0.0"],);
    }

    /// The `(observer_id, signal_refs, param_refs, uses_result)` stub of every
    /// contract on the interaction named `name`, in lowering order.
    fn observer_stubs<'a>(
        checked: &'a CheckedPackage,
        name: &str,
    ) -> Vec<(&'a str, Vec<&'a str>, Vec<&'a str>, bool)> {
        let contracts = match &interaction(checked, name).kind {
            Some(v2::decl::Kind::CommandDef(command)) => &command.contracts,
            Some(v2::decl::Kind::QueryDef(query)) => &query.contracts,
            _ => panic!("`{name}` carries no contracts"),
        };
        contracts
            .iter()
            .map(|contract| {
                (
                    contract.observer_id.as_str(),
                    contract
                        .signal_refs
                        .iter()
                        .map(String::as_str)
                        .collect::<Vec<_>>(),
                    contract
                        .param_refs
                        .iter()
                        .map(String::as_str)
                        .collect::<Vec<_>>(),
                    contract.uses_result,
                )
            })
            .collect()
    }

    #[test]
    fn contract_observer_ids_number_within_the_clause_kind() {
        // Task 12: `i` counts the interaction's clauses **of that kind**, so
        // two requires on one command are `[0]` and `[1]`.
        let checked = check_ridl(
            "app",
            &format!(
                "{CONTRACT_PRELUDE}interface I {{\n\
  command c(min: Speed, max: Speed) [\n\
    require min < max\n\
    require max <= MAX_SPEED\n\
  ] @[..50ms]\n\
}}\n"
            ),
        );
        assert!(codes(&checked).is_empty(), "got: {:?}", checked.diagnostics);
        assert_eq!(
            observer_stubs(&checked, "c"),
            [
                ("I.c.require[0]", vec![], vec!["min", "max"], false),
                ("I.c.require[1]", vec![], vec!["max"], false),
            ],
        );
    }

    #[test]
    fn appending_a_clause_does_not_renumber_the_earlier_observer_ids() {
        // The observer id is the handle that observer tooling, which does not
        // exist yet, is expected to
        // address a single clause by, so appending a clause must leave every
        // earlier id untouched — which is why `i` is scoped to the clause kind
        // rather than counted across kinds. (Removal is the known limitation,
        // pinned by the test below.)
        let one_require = check_ridl(
            "app",
            &format!(
                "{CONTRACT_PRELUDE}interface I {{\n\
  query q(w: Duration): Speed [\n\
    require w > 0ms\n\
  ] @[..50ms]\n\
}}\n"
            ),
        );
        assert_eq!(
            observer_stubs(&one_require, "q")[0].0,
            "I.q.require[0]",
            "the sole require is `[0]`",
        );

        // A second require appended after it: the first keeps `[0]`.
        let two_requires = check_ridl(
            "app",
            &format!(
                "{CONTRACT_PRELUDE}interface I {{\n\
  query q(w: Duration): Speed [\n\
    require w > 0ms\n\
    require w < 10s\n\
  ] @[..50ms]\n\
}}\n"
            ),
        );
        let ids: Vec<&str> = observer_stubs(&two_requires, "q")
            .iter()
            .map(|stub| stub.0)
            .collect();
        assert_eq!(ids, ["I.q.require[0]", "I.q.require[1]"]);

        // An `ensure` added beside the require: the require still reads `[0]`
        // and the ensure opens its own kind-scoped run at `[0]`.
        let require_and_ensure = check_ridl(
            "app",
            &format!(
                "{CONTRACT_PRELUDE}interface I {{\n\
  query q(w: Duration): Speed [\n\
    require w > 0ms\n\
    ensure  result >= 0.0\n\
  ] @[..50ms]\n\
}}\n"
            ),
        );
        let ids: Vec<&str> = observer_stubs(&require_and_ensure, "q")
            .iter()
            .map(|stub| stub.0)
            .collect();
        assert_eq!(ids, ["I.q.require[0]", "I.q.ensure[0]"]);
    }

    #[test]
    fn removing_a_clause_renumbers_the_survivors_known_limitation() {
        // The index is **positional**: it is stable under append (the test
        // above) but a clause *removal* shifts every later clause of the same
        // kind down one, so a surviving id starts addressing a different
        // predicate. Deleting the first of two requires moves the survivor
        // from `[1]` to `[0]`.
        //
        // This is known and accepted behavior, not an oversight — pinned here
        // so it can never be re-discovered as a regression. A tombstone or
        // explicit-index mechanism is recorded against ADR-0008.
        let both = check_ridl(
            "app",
            &format!(
                "{CONTRACT_PRELUDE}interface I {{\n\
  command c(min: Speed, max: Speed) [\n\
    require min < max\n\
    require max <= MAX_SPEED\n\
  ] @[..50ms]\n\
}}\n"
            ),
        );
        let stubs = observer_stubs(&both, "c");
        let survivor = &stubs[1];
        assert_eq!(
            (survivor.0, &survivor.2),
            ("I.c.require[1]", &vec!["max"]),
            "with both clauses present, `max <= MAX_SPEED` is `[1]`",
        );

        // The first require deleted: the same surviving predicate now answers
        // to `[0]`.
        let first_removed = check_ridl(
            "app",
            &format!(
                "{CONTRACT_PRELUDE}interface I {{\n\
  command c(min: Speed, max: Speed) [\n\
    require max <= MAX_SPEED\n\
  ] @[..50ms]\n\
}}\n"
            ),
        );
        let stubs = observer_stubs(&first_removed, "c");
        let survivor = &stubs[0];
        assert_eq!(
            (survivor.0, &survivor.2),
            ("I.c.require[0]", &vec!["max"]),
            "the survivor renumbers to `[0]` — the accepted limitation",
        );
    }

    #[test]
    fn ridl_401_interaction_redeclared_under_a_reserved_name() {
        let checked = check_ridl(
            "app",
            &format!(
                "{PRELUDE}interface I {{\n  reserved resetCounters\n  query resetCounters(w: Speed): Speed @[..50ms]\n}}\n"
            ),
        );
        // `resetCounters` is also mutation-named, so the lint fires
        // alongside: the two rules are independent and both hold here.
        assert_eq!(codes(&checked), vec!["RIDL-401", "RIDL-404"]);
    }

    #[test]
    fn ridl_402_duplicate_interaction_name_first_wins() {
        let checked = check_ridl(
            "app",
            &format!(
                "{PRELUDE}interface I {{\n  signal a : Speed @10ms\n  event a : Speed\n  query b(): Speed @[..50ms]\n}}\n"
            ),
        );
        assert_eq!(codes(&checked), vec!["RIDL-402"]);

        // The loser is excluded and holds no ordinal slot — lowering keeps
        // exactly the first declaration. What the ordinals then are, and which
        // kind survives, is `ridl_402_duplicate_lowers_first_wins_into_the_ir`.
        assert_eq!(interface_walk(&checked), [("a", 1), ("b", 2)]);
    }

    /// RIDL-106 narrowed and RIDL-103 widened, in one place (ADR-0015
    /// decision 6): `command` and `query` admit the range form now, so a
    /// strict period on them is RIDL-103 — the same rule that already covered
    /// `event`, stated over every kind but `signal` — and `fixed` is the one
    /// kind whose annotation is still RIDL-106.
    #[test]
    fn ridl_106_timing_on_fixed_and_ridl_103_strict_period_on_rpc() {
        let on_fixed = check_ridl(
            "app",
            &format!("{PRELUDE}interface I {{\n  fixed v : Version @10ms\n}}\n"),
        );
        assert_eq!(codes(&on_fixed), vec!["RIDL-106"]);
        let message = &on_fixed.diagnostics[0].message;
        assert!(
            message.starts_with("a timing annotation is not valid on `fixed`"),
            "{message}",
        );
        assert!(
            message.contains("provisioned externally"),
            "the message must say why `fixed` carries no timing: {message}",
        );
        assert!(
            message.contains("`command` and `query`"),
            "the message must name the kinds that do carry timing: {message}",
        );

        for (kind, member) in [
            ("command", "command c() @10ms"),
            ("query", "query q(): Speed @10ms"),
        ] {
            let checked = check_ridl("app", &format!("{PRELUDE}interface I {{\n  {member}\n}}\n"));
            assert_eq!(codes(&checked), vec!["RIDL-103"], "{kind}");
            assert!(
                checked.diagnostics[0]
                    .message
                    .contains("not isochronous by contract"),
                "{kind}: the message must name the RPC reason: {}",
                checked.diagnostics[0].message,
            );
        }
    }

    #[test]
    fn form_102_init_on_event_and_fixed() {
        let on_event = check_ridl(
            "app",
            &format!("{PRELUDE}interface I {{\n  event e : Speed = 3.0\n}}\n"),
        );
        // FORM-102 for the init; the untimed event then draws RIDL-100
        // (default applied).
        assert_eq!(codes(&on_event), vec!["FORM-102", "RIDL-100"]);
        assert_eq!(
            on_event.diagnostics[0].message,
            "init value not valid on event",
        );

        let on_fixed = check_ridl(
            "app",
            &format!("{PRELUDE}interface I {{\n  fixed v : Version = \"1.0.0\"\n}}\n"),
        );
        assert_eq!(codes(&on_fixed), vec!["FORM-102"]);
        assert_eq!(
            on_fixed.diagnostics[0].message,
            "init value not valid on fixed",
        );
    }

    #[test]
    fn form_102_payload_and_param_narrowing() {
        // The grammar over-approximates payloads and params as FieldType
        // (task 3); the checker narrows to the reference Appendix C shapes.
        let tuple_signal = check_ridl(
            "app",
            &format!("{PRELUDE}interface I {{\n  signal s : (a: Speed, b: Speed) @10ms\n}}\n"),
        );
        assert_eq!(codes(&tuple_signal), vec!["FORM-102"]);
        assert_eq!(
            tuple_signal.diagnostics[0].message,
            "signal payload must be a named type",
        );

        let primitive_event = check_ridl(
            "app",
            &format!("{PRELUDE}interface I {{\n  event e : integer [0..5]\n}}\n"),
        );
        // FORM-102 for the payload; the untimed event then draws RIDL-100
        // (default applied).
        assert_eq!(codes(&primitive_event), vec!["FORM-102", "RIDL-100"]);
        assert_eq!(
            primitive_event.diagnostics[0].message,
            "event payload must be a named type",
        );

        let map_fixed = check_ridl(
            "app",
            &format!("{PRELUDE}interface I {{\n  fixed f : [Version: Speed; 0..3]\n}}\n"),
        );
        assert_eq!(codes(&map_fixed), vec!["FORM-102"]);
        assert_eq!(
            map_fixed.diagnostics[0].message,
            "fixed payload must be a named type or an array",
        );

        let stream_fixed = check_ridl(
            "app",
            &format!("{PRELUDE}interface I {{\n  fixed f : <Speed>\n}}\n"),
        );
        assert_eq!(codes(&stream_fixed), vec!["FORM-102"]);
        assert_eq!(
            stream_fixed.diagnostics[0].message,
            "stream `<T>` not valid on fixed",
        );

        let tuple_param = check_ridl(
            "app",
            &format!("{PRELUDE}interface I {{\n  command c(p: (a: Speed)) @[..50ms]\n}}\n"),
        );
        assert_eq!(codes(&tuple_param), vec!["FORM-102"]);
        assert_eq!(
            tuple_param.diagnostics[0].message,
            "command parameter must be a named type or a stream",
        );

        // The Appendix C `fixed_type` admits arrays (`[Label; 0..32]`).
        let array_fixed = check_ridl(
            "app",
            &format!("{PRELUDE}interface I {{\n  fixed caps : [Label; 0..32]\n}}\n"),
        );
        assert!(
            codes(&array_fixed).is_empty(),
            "got: {:?}",
            array_fixed.diagnostics
        );
    }

    #[test]
    fn freed_words_are_identifiers_in_a_ridl_source() {
        // driftsys/ridl#370: a word that left the registry is legal in every
        // identifier position of a ridl source.
        let checked = check_ridl(
            "app",
            &format!(
                "{PRELUDE}struct Surface {{\n  view: Speed\n  agent: Speed\n}}\n\
                 interface Display {{\n  signal input : Speed @10ms\n  \
                 command navigate(scroll: Speed, drag: Speed) @[..50ms]\n  \
                 query observe(): Speed @[..50ms]\n  event action : Surface @[100ms..1s]\n}}\n"
            ),
        );
        assert_eq!(
            codes(&checked),
            Vec::<&str>::new(),
            "{:?}",
            checked.diagnostics
        );
        let package = check_ridl(
            "agent",
            "package agent\ntype Speed: km/h [0.0..300.0 step 0.5]\n",
        );
        assert_eq!(
            codes(&package),
            Vec::<&str>::new(),
            "{:?}",
            package.diagnostics
        );
    }

    #[test]
    fn form_106_107_108_attribute_allow_list() {
        // The registry (ridl_core::attributes): a key with a row that does not
        // name this site is FORM-107, a key with no row FORM-106, a key twice
        // FORM-108. `persist` has no row, so it moved from FORM-107 to
        // FORM-106.
        let known = check_ridl(
            "app",
            &format!("{PRELUDE}interface I {{\n  command c() [ persist ] @[..50ms]\n}}\n"),
        );
        assert_eq!(codes(&known), vec!["FORM-106"]);
        assert!(
            known.diagnostics[0].message.contains("persist"),
            "got: {}",
            known.diagnostics[0].message,
        );

        let unknown = check_ridl(
            "app",
            &format!("{PRELUDE}interface I {{\n  command c() [ frobnicate ] @[..50ms]\n}}\n"),
        );
        assert_eq!(codes(&unknown), vec!["FORM-106"]);

        let duplicate = check_ridl(
            "app",
            &format!("{PRELUDE}interface I {{\n  command c() [ persist, persist ] @[..50ms]\n}}\n"),
        );
        assert_eq!(codes(&duplicate), vec!["FORM-106", "FORM-106", "FORM-108"]);

        let assignment = check_ridl(
            "app",
            &format!("{PRELUDE}interface I {{\n  signal s : Speed @10ms [ labels = (A) ]\n}}\n"),
        );
        assert_eq!(codes(&assignment), vec!["FORM-107"]);
    }

    #[test]
    fn a_registered_rsdl_key_on_a_member_is_form_107() {
        // `tier` has a row whose sites are rsdl declarations only.
        let checked = check_ridl(
            "app",
            &format!("{PRELUDE}interface I {{\n  command c() [ tier = PLATFORM ] @[..50ms]\n}}\n"),
        );
        assert_eq!(codes(&checked), vec!["FORM-107"]);
    }

    #[test]
    fn typl_301_stream_on_a_struct_field_in_a_ridl_file() {
        // The ridl-profile parser accepts `<T>` in every type position and
        // defers the struct-field/collection rejection to the checker (task 3
        // hand-off; ridl §12.3 — typl TYPL-301 territory).
        let checked = check_ridl("app", &format!("{PRELUDE}struct S {{\n  x: <Speed>\n}}\n"));
        assert_eq!(codes(&checked), vec!["TYPL-301"]);
    }

    #[test]
    fn stream_in_a_command_return_draws_ridl_104_and_not_typl_301() {
        // A command return is RIDL-104 whatever its shape, so a stream there
        // draws that one diagnostic and no stream-position diagnostic (typl
        // reference, the TYPL-301 row of the diagnostic table).
        let source = format!("{PRELUDE}interface I {{\n  command c(): <Speed> @[..50ms]\n}}\n");
        let checked = check_ridl("app", &source);
        assert_eq!(codes(&checked), vec!["RIDL-104"]);
        // The diagnostic is the return-type one, on the whole return type —
        // not one emitted over the stream's element type.
        let diagnostic = &checked.diagnostics[0];
        assert!(
            diagnostic.message.starts_with("return type on command"),
            "got: {}",
            diagnostic.message,
        );
        let range = diagnostic.primary.range;
        assert_eq!(
            &source[usize::from(range.start())..usize::from(range.end())],
            "<Speed>",
        );
    }

    #[test]
    fn error_modifier_on_interface_is_rejected() {
        let checked = check_ridl("app", "package app\nerror interface I { }\n");
        assert_eq!(codes(&checked), vec!["TYPL-212"]);
        assert!(
            checked.diagnostics[0].message.contains("interface"),
            "got: {}",
            checked.diagnostics[0].message,
        );

        let internal = check_ridl("app", "package app\ninternal interface I { }\n");
        assert!(
            codes(&internal).is_empty(),
            "got: {:?}",
            internal.diagnostics
        );
    }

    #[test]
    fn interface_in_type_position_is_rejected() {
        let checked = check_ridl("app", "package app\ninterface I { }\nstruct S { f: I }\n");
        let checked = without_missing_docs(checked);
        assert_eq!(
            messages(&checked),
            vec!["expected a type, but `I` names an interface"],
        );
        // Still uncoded: ADR-0008 decision 21 allocates RIDL-111 for this
        // error, and no pass emits it yet. TYPL-011 is the unknown-name arm
        // only (driftsys/ridl#543).
        assert_eq!(codes(&checked), vec![""]);
    }

    #[test]
    fn payload_resolves_through_an_import_and_unknown_keeps_the_e1_message() {
        let mut db = RidlDatabase::default();
        let std = std_package(&mut db);
        let veh = package(
            &db,
            "veh.common",
            "package veh.common\ntype Speed: km/h [0.0..300.0 step 0.5]\n",
        );
        let app = ridl_package(
            &db,
            "app",
            "package app\nimport veh.common.Speed\ninterface I {\n  signal s : Speed @10ms\n}\n",
        );
        let ws = Workspace::new(&db, vec![app, veh], BTreeMap::new());
        let checked = check_package(&db, ws, app, std);
        let checked = without_missing_docs(checked);
        assert!(
            checked.diagnostics.is_empty(),
            "the imported payload resolves, got: {:?}",
            checked.diagnostics,
        );

        let broken = check_ridl(
            "app",
            "package app\ninterface I {\n  signal s : NoSuchType @10ms\n}\n",
        );
        assert_eq!(messages(&broken), vec!["unknown type name `NoSuchType`"]);
        assert_eq!(codes(&broken), vec!["TYPL-011"]);
    }

    /// A type path that names no visible declaration draws TYPL-011 on the
    /// path (driftsys/ridl#543), in ten positions that take a type
    /// reference: a struct field, a parameter, a query return, a stream
    /// element, a signal payload, an event payload, a fixed payload, a union
    /// arm, an enumset backing enum, and a map key (driftsys/ridl#567). The
    /// span covers the written path, a bare name and a qualified one alike.
    #[test]
    fn typl_011_unresolved_type_path_in_ten_type_reference_positions() {
        let positions = [
            ("field", "struct S {\n  x: Missing\n}\n", "Missing"),
            (
                "map key",
                "struct S {\n  x: [app.Missing : Speed; 0..4]\n}\n",
                "app.Missing",
            ),
            (
                "signal payload",
                "interface I {\n  signal s : Missing @10ms\n}\n",
                "Missing",
            ),
            (
                "event payload",
                "interface I {\n  event e : Missing @[100ms..1s]\n}\n",
                "Missing",
            ),
            (
                "parameter",
                "interface I {\n  command c(x: app.Missing) @[..50ms]\n}\n",
                "app.Missing",
            ),
            (
                "query return",
                "interface I {\n  query q(): Missing @[..50ms]\n}\n",
                "Missing",
            ),
            (
                "stream element",
                "interface I {\n  query q(): <Missing> @[..50ms]\n}\n",
                "Missing",
            ),
            (
                "fixed payload",
                "interface I {\n  fixed f : Missing\n}\n",
                "Missing",
            ),
            (
                "union arm",
                "union U { ok : Speed, err : Missing }\n",
                "Missing",
            ),
            (
                "enumset backing enum",
                "enumset Flags : Missing\n",
                "Missing",
            ),
        ];
        for (position, body, written) in positions {
            let source = format!("{PRELUDE}{body}");
            let checked = check_ridl("app", &source);
            let checked = without_missing_docs(checked);
            assert_eq!(codes(&checked), vec!["TYPL-011"], "{position}");
            assert_eq!(
                messages(&checked),
                vec![format!("unknown type name `{written}`").as_str()],
                "{position}",
            );
            let range = checked.diagnostics[0].primary.range;
            assert_eq!(
                &source[usize::from(range.start())..usize::from(range.end())],
                written,
                "{position}: the span must cover exactly the written path",
            );
        }
    }

    /// A qualified reference to another package's `internal` declaration is
    /// not visible from here (typl §3.3), so it draws the same TYPL-011 as a
    /// name no package declares: the code covers "no visible declaration",
    /// not only "no declaration".
    #[test]
    fn typl_011_on_a_qualified_reference_to_a_foreign_internal_type() {
        let mut db = RidlDatabase::default();
        let std = std_package(&mut db);
        let veh = package(
            &db,
            "veh.common",
            "package veh.common\ninternal type Hidden: km/h [0.0..300.0 step 0.5]\n",
        );
        let app = ridl_package(
            &db,
            "app",
            "package app\ninterface I {\n  signal s : veh.common.Hidden @10ms\n}\n",
        );
        let ws = Workspace::new(&db, vec![app, veh], BTreeMap::new());
        let checked = check_package(&db, ws, app, std);
        let checked = without_missing_docs(checked);
        assert_eq!(codes(&checked), vec!["TYPL-011"]);
        assert_eq!(
            messages(&checked),
            vec!["unknown type name `veh.common.Hidden`"],
        );
    }

    /// An import that names another package's `internal` declaration binds
    /// nothing (typl §3.3), so a use of the imported name draws TYPL-011 at
    /// the use: the import names a declaration that is not visible from
    /// this package (driftsys/ridl#567).
    #[test]
    fn typl_011_on_a_name_an_import_names_but_does_not_bind() {
        let mut db = RidlDatabase::default();
        let std = std_package(&mut db);
        let veh = package(
            &db,
            "veh.common",
            "package veh.common\ninternal type Hidden: km/h [0.0..300.0 step 0.5]\n",
        );
        let source =
            "package app\nimport veh.common.Hidden\ninterface I {\n  signal s : Hidden @10ms\n}\n";
        let app = ridl_package(&db, "app", source);
        let ws = Workspace::new(&db, vec![app, veh], BTreeMap::new());
        let checked = check_package(&db, ws, app, std);
        let checked = without_missing_docs(checked);
        assert_eq!(codes(&checked), vec!["TYPL-011"]);
        assert_eq!(messages(&checked), vec!["unknown type name `Hidden`"]);
        let range = checked.diagnostics[0].primary.range;
        let use_start = source.find(": Hidden").expect("the use is in the fixture") + 2;
        assert_eq!(usize::from(range.start()), use_start);
        assert_eq!(usize::from(range.end()), use_start + "Hidden".len());
    }

    /// A qualified reference to an `internal` declaration of the checked
    /// package itself is visible (typl §3.3 hides an `internal` declaration
    /// from other packages only), so it draws no diagnostic. The struct is
    /// `internal` too, so TYPL-005 does not apply. This pins the
    /// same-package half of the visibility guard in `lookup_path_in`: a guard
    /// that hid every `internal` declaration would report TYPL-011 here
    /// (driftsys/ridl#567).
    #[test]
    fn a_qualified_reference_to_a_same_package_internal_type_resolves() {
        let checked = check_ridl(
            "app",
            "package app\ninternal type Hidden: km/h [0.0..300.0 step 0.5]\ninternal struct S {\n  x: app.Hidden\n}\n",
        );
        assert!(
            checked.diagnostics.is_empty(),
            "got: {:?}",
            checked.diagnostics
        );
    }

    /// The two spellings of `veh.common`'s own internal type in the declared
    /// type of its constant `MAX`: qualified and bare.
    const HIDDEN_SPELLINGS: [&str; 2] = ["veh.common.Hidden", "Hidden"];

    /// `veh.common`, with `MAX` declared with the type spelled `spelling`.
    fn hidden_max_package(db: &RidlDatabase, spelling: &str) -> Package {
        package(
            db,
            "veh.common",
            &format!(
                "package veh.common\ninternal type Hidden: integer [0..10]\nconst MAX: {spelling} = 5\n"
            ),
        )
    }

    /// A qualified path is interpreted in the view of the package that wrote
    /// it, so the visibility guard asks whether that package owns the
    /// `internal` declaration, not whether the checked package does. `MAX`
    /// writes its type as `veh.common.Hidden` in `veh.common`, which owns
    /// `Hidden`; checking `app` resolves that path in `veh.common`'s view and
    /// finds `Hidden`, so `const USE: Visible = MAX` is TYPL-108 (§5.7) in
    /// both spellings. The qualified spelling used to give no diagnostic,
    /// because the guard compared with `app` and hid `Hidden`
    /// (driftsys/ridl#643).
    #[test]
    fn typl_108_through_a_qualified_internal_type_in_the_defining_package_view() {
        for spelling in HIDDEN_SPELLINGS {
            let mut db = RidlDatabase::default();
            let std = std_package(&mut db);
            let veh = hidden_max_package(&db, spelling);
            let app = package(
                &db,
                "app",
                "package app\nimport veh.common.MAX\ntype Visible: integer [0..10]\nconst USE: Visible = MAX\n",
            );
            let ws = Workspace::new(&db, vec![app, veh], BTreeMap::new());
            let checked = without_missing_docs(check_package(&db, ws, app, std));
            assert_eq!(codes(&checked), vec!["TYPL-108"], "spelling `{spelling}`");
            assert!(
                checked.diagnostics[0].message.contains("Hidden"),
                "spelling `{spelling}`: {}",
                checked.diagnostics[0].message
            );
        }
    }

    /// Checking `veh.common` itself still sees that the public `MAX` exposes
    /// the `internal` type `Hidden` (TYPL-005, typl §3.3), in both spellings.
    #[test]
    fn typl_005_on_a_public_const_of_its_own_internal_type_in_both_spellings() {
        for spelling in HIDDEN_SPELLINGS {
            let mut db = RidlDatabase::default();
            let std = std_package(&mut db);
            let veh = hidden_max_package(&db, spelling);
            let ws = Workspace::new(&db, vec![veh], BTreeMap::new());
            let checked = without_missing_docs(check_package(&db, ws, veh, std));
            assert_eq!(codes(&checked), vec!["TYPL-005"], "spelling `{spelling}`");
        }
    }

    /// The other direction of the guard in `lookup_path_in`: the checked
    /// package owns the `internal` type, but the path is written in another
    /// package's view. `app` declares `const MAX: veh.common.Hidden`, which
    /// `app` cannot see (typl §3.3), so `MAX` has no named type. Checking
    /// `veh.common`, which imports `app.MAX`, resolves that path in `app`'s
    /// view and must not find `Hidden`, so `const USE: Visible = MAX` draws
    /// no TYPL-108. A guard that also accepted the checked package as the
    /// owner would find `Hidden` and report TYPL-108.
    #[test]
    fn no_typl_108_through_a_qualified_internal_type_written_in_a_foreign_view() {
        let mut db = RidlDatabase::default();
        let std = std_package(&mut db);
        let app = package(
            &db,
            "app",
            "package app\nconst MAX: veh.common.Hidden = 5\n",
        );
        let veh = package(
            &db,
            "veh.common",
            "package veh.common\nimport app.MAX\ninternal type Hidden: integer [0..10]\ninternal type Visible: integer [0..10]\ninternal const USE: Visible = MAX\n",
        );
        let ws = Workspace::new(&db, vec![app, veh], BTreeMap::new());
        let checked = without_missing_docs(check_package(&db, ws, veh, std));
        assert_eq!(codes(&checked), Vec::<&str>::new());
    }

    // --- qualified references into a remote unit (ADR-0002 §5) ------------

    const REMOTE_URL: &str = "https://registry.example.com/veh/common@v1";
    const REMOTE_URL_B: &str = "https://registry.example.com/lib/b@v1";

    /// A single-file package of the remote unit loaded for `url`, with its
    /// own `[imports]`.
    fn remote_package(
        db: &RidlDatabase,
        name: &str,
        url: &str,
        text: &str,
        imports: &[(&str, &str)],
    ) -> Package {
        let file = InputFile::new(
            db,
            format!("cache/{}.typl", name.replace('.', "/")),
            text.to_string(),
        );
        Package::new(
            db,
            name.to_string(),
            name.split('.').take(2).collect::<Vec<_>>().join("."),
            vec![file],
            PackageOrigin::Remote {
                url: url.to_string(),
            },
            imports
                .iter()
                .map(|(key, url)| (key.to_string(), url.to_string()))
                .collect(),
            TimingDefaults::default(),
            None,
        )
    }

    /// A workspace member `app` whose own `[imports]` is `imports`.
    fn member_with_imports(db: &RidlDatabase, text: &str, imports: &[(&str, &str)]) -> Package {
        Package::new(
            db,
            "app".to_string(),
            "app".to_string(),
            vec![InputFile::new(
                db,
                "app/app.ridl".to_string(),
                text.to_string(),
            )],
            PackageOrigin::WorkspaceMember,
            imports
                .iter()
                .map(|(key, url)| (key.to_string(), url.to_string()))
                .collect(),
            TimingDefaults::default(),
            None,
        )
    }

    /// The qualified reference `veh.common.Speed` applies the visibility of
    /// an `import` (ADR-0002 §5): a member that pins nothing does not reach
    /// a remote package loaded for a sibling's pin, and draws the error an
    /// unpinned import draws, not TYPL-011.
    #[test]
    fn a_qualified_reference_does_not_reach_a_siblings_remote_package() {
        let mut db = RidlDatabase::default();
        let std = std_package(&mut db);
        let common = remote_package(
            &db,
            "veh.common",
            REMOTE_URL,
            "package veh.common\ntype Speed: km/h\n",
            &[],
        );
        let app = member_with_imports(
            &db,
            "package app\nstruct Fast { v: veh.common.Speed }\n",
            &[],
        );
        let ws = Workspace::new(&db, vec![app, common], BTreeMap::new());
        let checked = without_missing_docs(check_package(&db, ws, app, std));
        let errors: Vec<_> = checked
            .diagnostics
            .iter()
            .filter(|d| d.severity == Severity::Error)
            .collect();
        assert_eq!(errors.len(), 1, "got: {:?}", checked.diagnostics);
        assert_eq!(errors[0].code, DiagCode::NONE);
        assert_eq!(
            errors[0].message,
            "unresolved reference `veh.common.Speed`: `veh.common` is not a workspace member and not declared in `[imports]`"
        );
    }

    /// The same reference binds when the member's own `[imports]` pin the
    /// unit's URL, with no import statement.
    #[test]
    fn a_qualified_reference_binds_through_the_members_pin() {
        let mut db = RidlDatabase::default();
        let std = std_package(&mut db);
        let common = remote_package(
            &db,
            "veh.common",
            REMOTE_URL,
            "package veh.common\ntype Speed: km/h\n",
            &[],
        );
        let app = member_with_imports(
            &db,
            "package app\nstruct Fast { v: veh.common.Speed }\n",
            &[("veh.common", REMOTE_URL)],
        );
        let ws = Workspace::new(&db, vec![app, common], BTreeMap::new());
        let checked = check_package(&db, ws, app, std);
        assert_eq!(
            codes(&checked),
            Vec::<&str>::new(),
            "{:?}",
            checked.diagnostics
        );
        let Some(v2::decl::Kind::StructDef(def)) = &checked.ir.decls[0].kind else {
            panic!("a struct");
        };
        let Some(v2::struct_member::Member::Field(field)) = &def.members[0].member else {
            panic!("a field");
        };
        assert_eq!(
            field.r#type.as_ref().unwrap().kind,
            Some(v2::field_type::Kind::Named("veh.common.Speed".to_string()))
        );
    }

    /// A package of one remote unit reaches a package of another remote
    /// unit by a qualified reference only through a key of its own
    /// `[imports]`: the consumer's pin of both units does not make one
    /// visible to the other.
    #[test]
    fn a_remote_unit_does_not_reach_another_remote_unit_by_a_qualified_reference() {
        let mut db = RidlDatabase::default();
        let std = std_package(&mut db);
        let b = remote_package(
            &db,
            "lib.b",
            REMOTE_URL_B,
            "package lib.b\ntype T: km/h\n",
            &[],
        );
        let a = remote_package(
            &db,
            "lib.a",
            REMOTE_URL,
            "package lib.a\nstruct S { t: lib.b.T }\n",
            &[],
        );
        let app = member_with_imports(
            &db,
            "package app\n",
            &[("lib.a", REMOTE_URL), ("lib.b", REMOTE_URL_B)],
        );
        let ws = Workspace::new(&db, vec![app, a, b], BTreeMap::new());
        let hidden = without_missing_docs(check_package(&db, ws, a, std));
        assert_eq!(
            hidden
                .diagnostics
                .iter()
                .map(|d| d.message.as_str())
                .collect::<Vec<_>>(),
            vec![
                "unresolved reference `lib.b.T`: `lib.b` is not a workspace member and not declared in `[imports]`"
            ]
        );

        let a = remote_package(
            &db,
            "lib.a",
            REMOTE_URL,
            "package lib.a\nstruct S { t: lib.b.T }\n",
            &[("lib.b", REMOTE_URL_B)],
        );
        let ws = Workspace::new(&db, vec![app, a, b], BTreeMap::new());
        let bound = check_package(&db, ws, a, std);
        assert_eq!(codes(&bound), Vec::<&str>::new(), "{:?}", bound.diagnostics);
    }

    /// A path that `const MAX: lib.b.Torque` of a remote package writes is
    /// read in that package's view, so it finds `lib.b` through the pin of
    /// `lib.a`'s own `[imports]`, not through the pins of the checked
    /// package. `app` pins only `lib.a`, so a lookup in the checked
    /// package's view would not find `lib.b`, `MAX` would have no named type,
    /// and `const FAST: Speed = MAX` would draw nothing instead of the
    /// nominal-identity error TYPL-108.
    #[test]
    fn typl_108_through_a_qualified_type_in_a_remote_packages_view() {
        let mut db = RidlDatabase::default();
        let std = std_package(&mut db);
        let b = remote_package(
            &db,
            "lib.b",
            REMOTE_URL_B,
            "package lib.b\ntype Torque: integer [0..10]\n",
            &[],
        );
        let a = remote_package(
            &db,
            "lib.a",
            REMOTE_URL,
            "package lib.a\nconst MAX: lib.b.Torque = 5\n",
            &[("lib.b", REMOTE_URL_B)],
        );
        let app = member_with_imports(
            &db,
            "package app\nimport lib.a.MAX\ntype Speed: integer [0..10]\nconst FAST: Speed = MAX\n",
            &[("lib.a", REMOTE_URL)],
        );
        let ws = Workspace::new(&db, vec![app, a, b], BTreeMap::new());
        let checked = without_missing_docs(check_package(&db, ws, app, std));
        assert_eq!(
            codes(&checked),
            vec!["TYPL-108"],
            "{:?}",
            checked.diagnostics
        );
        assert!(
            checked.diagnostics[0].message.contains("lib.b.Torque"),
            "{}",
            checked.diagnostics[0].message
        );
    }

    /// A qualifier that names no loaded package at all is the ordinary
    /// unknown type name, TYPL-011, not the error a hidden package draws.
    #[test]
    fn a_qualifier_that_names_no_loaded_package_is_typl_011() {
        let mut db = RidlDatabase::default();
        let std = std_package(&mut db);
        let app = member_with_imports(&db, "package app\nstruct S {\n  x: ext.Foo\n}\n", &[]);
        let ws = Workspace::new(&db, vec![app], BTreeMap::new());
        let checked = without_missing_docs(check_package(&db, ws, app, std));
        assert_eq!(
            codes(&checked),
            vec!["TYPL-011"],
            "{:?}",
            checked.diagnostics
        );
        assert_eq!(messages(&checked), vec!["unknown type name `ext.Foo`"]);
    }

    /// `app` pins `lib` to one unit and `lib.b` to another, so the longest
    /// key wins for `lib.b`. The only loaded package named `lib.b` belongs to
    /// the first unit, so the pinned unit holds no such package: a qualified
    /// reference draws the error naming the second URL, not the not-pinned
    /// message and not a binding to the package of the other unit.
    #[test]
    fn a_qualified_reference_uses_the_longest_pinned_key_and_its_unit() {
        let mut db = RidlDatabase::default();
        let std = std_package(&mut db);
        let other_unit = remote_package(
            &db,
            "lib.b",
            REMOTE_URL,
            "package lib.b\ntype T: integer [0..10]\n",
            &[],
        );
        let app = member_with_imports(
            &db,
            "package app\nstruct S {\n  x: lib.b.T\n}\n",
            &[("lib", REMOTE_URL), ("lib.b", REMOTE_URL_B)],
        );
        let ws = Workspace::new(&db, vec![app, other_unit], BTreeMap::new());
        let checked = without_missing_docs(check_package(&db, ws, app, std));
        // The error has no diagnostic code, as every unresolved import has none.
        assert_eq!(codes(&checked), vec![""], "{:?}", checked.diagnostics);
        let expected = format!(
            "unresolved reference `lib.b.T`: `lib.b` is not a package of the remote unit at `{REMOTE_URL_B}`"
        );
        assert_eq!(messages(&checked), vec![expected.as_str()]);
    }

    /// The same longest-key rule applies to a doc link: `[lib.b.T]` does not
    /// resolve to the package of the unit pinned by the shorter key.
    #[test]
    fn a_doc_link_uses_the_longest_pinned_key_and_its_unit() {
        let mut db = RidlDatabase::default();
        let std = std_package(&mut db);
        let other_unit = remote_package(
            &db,
            "lib.b",
            REMOTE_URL,
            "package lib.b\ntype T: integer [0..10]\n",
            &[],
        );
        let app = member_with_imports(
            &db,
            "package app\n/// See [lib.b.T].\nstruct S {\n  a: boolean\n}\n",
            &[("lib", REMOTE_URL), ("lib.b", REMOTE_URL_B)],
        );
        let ws = Workspace::new(&db, vec![app, other_unit], BTreeMap::new());
        let checked = without_missing_docs(check_package(&db, ws, app, std));
        assert_eq!(
            codes(&checked),
            vec!["TYPL-401"],
            "{:?}",
            checked.diagnostics
        );
        assert_eq!(
            messages(&checked),
            vec!["doc link `lib.b.T` does not resolve to a declaration"]
        );
    }

    // The ridl §11 ordinal assignment over the Appendix A interface — 1-based,
    // declaration order, one sequence across all kinds, the reserved tombstone
    // counted at #6 — is asserted on the lowered IR by
    // `appendix_a_interactions_carry_the_worked_ordinals` and
    // `appendix_a_tombstone_stores_its_ordinal_twice_and_they_agree` below.

    // --- the lowering to IR v2 --------------------------------------

    /// The veh.common vocabulary the Appendix A contract package imports.
    const APPENDIX_A_COMMON: &str = "\
package veh.common

/// Vehicle speed over ground
type Speed       : km/h [0.0..MAX_SPEED step 0.5]

/// Coolant / ambient temperature
type Temperature : Cel  [-40.0..125.0 step 0.1]

const MAX_SPEED : Speed = 250.0

enum GearPosition {
  PARK    = 0
  DRIVE   = 1
  REVERSE = 2
  NEUTRAL = 3
}

enum Warning {
  LOW_FUEL     = 0
  CHECK_ENGINE = 1
  DOOR_OPEN    = 2
  SEATBELT     = 3
}

enumset WarningFlags : Warning
";

    /// The ridl reference Appendix A package — the local vocabulary plus the
    /// full `VehicleStatus` contract, member for member.
    const APPENDIX_A_PACKAGE: &str = "\
package veh.cluster

import veh.common.Speed
import veh.common.Temperature
import veh.common.MAX_SPEED
import veh.common.GearPosition
import veh.common.WarningFlags

// --- vocabulary local to this contract ---

struct DoorPayload {
  sensorId : integer [0..15]
  isOpen   : boolean
}

struct DiagFilter {
  severity : integer [0..5]
  category : Label?
}

struct FaultEvent {
  code      : integer [0..65535]
  message   : Message
  timestamp : Timestamp
}

error enum DiagError {
  FILTER_INVALID   = 0
  STORAGE_BUSY     = 1
  ACCESS_DENIED    = 2
}

struct FaultPage {
  faults : [FaultEvent; 0..64]
}

// --- the contract ---

/**
 * Main vehicle status interface.
 * @labels SIL_B, CAL_2, PRIVATE
 */
interface VehicleStatus {

  /// Current vehicle speed
  signal currentSpeed : Speed @10ms

  /// Engine temperature
  signal engineTemp : Temperature @[20ms..100ms]

  /// Active warnings
  signal warnings : WarningFlags @[50ms..1s]

  /// Raised on every door state change
  event doorOpened : DoorPayload @[50ms..500ms]

  /// Request a gear change
  command setGear(position: GearPosition) [
    require position != GearPosition.PARK || currentSpeed == 0.0
  ] @[20ms..200ms]

  reserved resetCounters

  /// Sliding-window average
  query getAverageSpeed(window: Duration): Speed [
    require window > 0ms
    ensure  result >= 0.0
  ] @[10ms..50ms]

  /// Fault history as a finite stream
  query streamFaults(filter: DiagFilter): <FaultEvent> @[..1s]

  /// Paged fault snapshot
  query getFaultPage(filter: DiagFilter): FaultPage | DiagError @[..100ms]

  fixed softwareVersion : Version
  fixed capabilities    : [Label; 0..32]
}
";

    /// Checks the two-package Appendix A workspace and returns the checked
    /// `veh.cluster` package.
    fn check_appendix_a() -> CheckedPackage {
        let mut db = RidlDatabase::default();
        let std = std_package(&mut db);
        let common = package(&db, "veh.common", APPENDIX_A_COMMON);
        let cluster = ridl_package(&db, "veh.cluster", APPENDIX_A_PACKAGE);
        let ws = Workspace::new(&db, vec![cluster, common], BTreeMap::new());
        check_package(&db, ws, cluster, std)
    }

    /// The interaction `Decl` named `name` in the first lowered interface.
    fn interaction<'a>(checked: &'a CheckedPackage, name: &str) -> &'a v2::Decl {
        checked
            .ir
            .interfaces
            .first()
            .unwrap_or_else(|| panic!("no interface lowered"))
            .interactions
            .iter()
            .find(|decl| decl.name == name)
            .unwrap_or_else(|| panic!("no interaction `{name}`"))
    }

    /// The `QueryDef` of the interaction named `name`.
    fn query_def<'a>(checked: &'a CheckedPackage, name: &str) -> &'a v2::QueryDef {
        let Some(v2::decl::Kind::QueryDef(query)) = &interaction(checked, name).kind else {
            panic!("`{name}` is not a query");
        };
        query
    }

    /// The `SignalDef` of the interaction named `name`.
    fn signal_def<'a>(checked: &'a CheckedPackage, name: &str) -> &'a v2::SignalDef {
        let Some(v2::decl::Kind::SignalDef(signal)) = &interaction(checked, name).kind else {
            panic!("`{name}` is not a signal");
        };
        signal
    }

    /// The `EventDef` of the interaction named `name`.
    fn event_def<'a>(checked: &'a CheckedPackage, name: &str) -> &'a v2::EventDef {
        let Some(v2::decl::Kind::EventDef(event)) = &interaction(checked, name).kind else {
            panic!("`{name}` is not an event");
        };
        event
    }

    /// The `CommandDef` of the interaction named `name`.
    fn command_def<'a>(checked: &'a CheckedPackage, name: &str) -> &'a v2::CommandDef {
        let Some(v2::decl::Kind::CommandDef(command)) = &interaction(checked, name).kind else {
            panic!("`{name}` is not a command");
        };
        command
    }

    /// Every spelling the toolchain reads today is dispatch with no shape
    /// (ADR-0012 decision 6, as amended on 2026-10-11).
    #[test]
    fn every_spelling_lowers_to_dispatch_and_no_shape() {
        let checked = check_ridl(
            "app",
            &format!(
                "{PRELUDE}interface I {{\n  signal s : Speed @10ms\n  event e : Speed @[100ms..1s]\n  \
                 command c() @[..50ms]\n  query q(): Speed @[..50ms]\n}}\n"
            ),
        );
        assert_eq!(codes(&checked), Vec::<&str>::new());
        assert_eq!(
            signal_def(&checked, "s").family,
            v2::Family::Dispatch as i32
        );
        assert_eq!(event_def(&checked, "e").family, v2::Family::Dispatch as i32);
        let command = command_def(&checked, "c");
        assert_eq!(command.family, v2::Family::Dispatch as i32);
        assert_eq!(command.shape, v2::Shape::None as i32);
        assert_eq!(query_def(&checked, "q").family, v2::Family::Dispatch as i32);
    }

    #[test]
    fn appendix_a_lowers_clean_and_its_ir_v2_json_is_the_golden() {
        let checked = check_appendix_a();
        assert!(
            !checked
                .diagnostics
                .iter()
                .any(|diagnostic| diagnostic.severity == Severity::Error),
            "Appendix A must lower without errors, got: {:?}",
            checked.diagnostics,
        );
        // Appendix A draws no advisory. Its `query getFaultPage(…)` used to
        // return the named union `FaultPageResult` and earn the lint
        // RIDL-308; the appendix now writes the inline `FaultPage | DiagError`
        // that general form §6.1 made canonical in return position (ADR-0008
        // decisions 1 and 19), so the lint no longer fires. RIDL-308 keeps a
        // living example in the ridl diagnostic showcase, which provokes it
        // independently. Its interface doc is a `/** */` block, which draws
        // TYPL-410 (`doc-comment-style`); that lint is `allow` by default, so
        // a driver drops it and it is not an advisory the appendix shows.
        assert_eq!(codes(&checked), ["TYPL-410"], "{:?}", checked.diagnostics);
        assert_eq!(checked.ir.name, "veh.cluster");
        assert_eq!(checked.ir.interfaces.len(), 1);
        let interface = &checked.ir.interfaces[0];
        assert_eq!(interface.name, "VehicleStatus");
        assert_eq!(interface.visibility, v2::Visibility::Public as i32);
        assert_eq!(interface.doc, "Main vehicle status interface.");
        assert_eq!(interface.labels, ["SIL_B", "CAL_2", "PRIVATE"]);
        insta::assert_snapshot!(
            "appendix_a_ir",
            v2::to_json_pretty(&checked.ir).expect("the appendix package serializes as IR JSON")
        );
    }

    #[test]
    fn appendix_a_interactions_carry_the_worked_ordinals() {
        // ridl §11 via the T5 assignment: 1-based, declaration order, one
        // sequence across all kinds, the tombstone counted at #6 (its Decl
        // name stays empty — the retired name lives in `Reserved.name`).
        let checked = check_appendix_a();
        let walk: Vec<(&str, u32)> = checked.ir.interfaces[0]
            .interactions
            .iter()
            .map(|decl| (decl.name.as_str(), decl.ordinal))
            .collect();
        assert_eq!(
            walk,
            [
                ("currentSpeed", 1),
                ("engineTemp", 2),
                ("warnings", 3),
                ("doorOpened", 4),
                ("setGear", 5),
                ("", 6),
                ("getAverageSpeed", 7),
                ("streamFaults", 8),
                ("getFaultPage", 9),
                ("softwareVersion", 10),
                ("capabilities", 11),
            ],
        );
    }

    #[test]
    fn appendix_a_tombstone_stores_its_ordinal_twice_and_they_agree() {
        // The T1 review contract note: the tombstone's ordinal is stored on
        // the `Decl` envelope AND inside `Reserved`; the schema cannot
        // enforce the agreement, so the lowering must.
        let checked = check_appendix_a();
        let tombstone = &checked.ir.interfaces[0].interactions[5];
        assert_eq!(tombstone.ordinal, 6);
        let Some(v2::decl::Kind::ReservedSlot(reserved)) = &tombstone.kind else {
            panic!("#6 is not a reserved tombstone: {:?}", tombstone.kind);
        };
        assert_eq!(
            reserved.ordinal, tombstone.ordinal,
            "Decl.ordinal and Reserved.ordinal must agree",
        );
        assert_eq!(reserved.name.as_deref(), Some("resetCounters"));
    }

    #[test]
    fn appendix_a_stream_return_lowers_to_field_type_stream() {
        let checked = check_appendix_a();
        let query = query_def(&checked, "streamFaults");
        let Some(v2::field_type::Kind::Named(param)) =
            &query.params[0].r#type.as_ref().unwrap().kind
        else {
            panic!("the filter parameter is not a named type");
        };
        assert_eq!(param, "DiagFilter", "same-package references stay bare");
        let Some(v2::return_type::Kind::Value(value)) = &query.return_type.as_ref().unwrap().kind
        else {
            panic!("streamFaults does not return a plain value");
        };
        let Some(v2::field_type::Kind::Stream(stream)) = &value.kind else {
            panic!("streamFaults does not return a stream");
        };
        assert_eq!(
            stream.element,
            Some(v2::stream_type::Element::Named("FaultEvent".to_string())),
        );
    }

    #[test]
    fn appendix_a_inline_result_return_lowers_as_a_fallible() {
        // Appendix A's getFaultPage returns the inline `FaultPage | DiagError`
        // — a synthesized `ReturnType.fallible`, never a named value.
        let checked = check_appendix_a();
        let query = query_def(&checked, "getFaultPage");
        let Some(v2::return_type::Kind::Fallible(fallible)) =
            &query.return_type.as_ref().unwrap().kind
        else {
            panic!("getFaultPage does not return an inline fallible");
        };
        assert_eq!(fallible.ok, "FaultPage");
        assert_eq!(fallible.err, "DiagError");
    }

    #[test]
    fn appendix_a_payloads_and_fixeds_lower_canonical_references() {
        let checked = check_appendix_a();
        // Imported payloads are fully qualified `pkg.Name` — never an alias,
        // never the bare imported spelling.
        assert_eq!(
            signal_def(&checked, "currentSpeed").payload,
            "veh.common.Speed"
        );
        assert_eq!(
            signal_def(&checked, "warnings").payload,
            "veh.common.WarningFlags"
        );
        // `fixed` payloads: an implicit `ridl.std` name is cross-package.
        let Some(v2::decl::Kind::FixedDef(version)) =
            &interaction(&checked, "softwareVersion").kind
        else {
            panic!("softwareVersion is not a fixed");
        };
        assert_eq!(
            version.payload.as_ref().unwrap().kind,
            Some(v2::field_type::Kind::Named("ridl.std.Version".to_string())),
        );
        let Some(v2::decl::Kind::FixedDef(caps)) = &interaction(&checked, "capabilities").kind
        else {
            panic!("capabilities is not a fixed");
        };
        let Some(v2::field_type::Kind::Array(array)) = &caps.payload.as_ref().unwrap().kind else {
            panic!("capabilities is not an array");
        };
        assert_eq!((array.min, array.max), (0, 32));
        assert_eq!(
            array.element.as_ref().unwrap().kind,
            Some(v2::field_type::Kind::Named("ridl.std.Label".to_string())),
        );
    }

    #[test]
    fn appendix_a_contracts_lower_kind_and_source_text() {
        // Task 11 lowers `Contract.kind` and the canonical source text; the
        // observer reference fields are task 12.
        let checked = check_appendix_a();
        let Some(v2::decl::Kind::CommandDef(set_gear)) = &interaction(&checked, "setGear").kind
        else {
            panic!("setGear is not a command");
        };
        assert_eq!(set_gear.contracts.len(), 1);
        assert_eq!(set_gear.contracts[0].kind, v2::ContractKind::Require as i32);
        assert_eq!(
            set_gear.contracts[0].source,
            "position != GearPosition.PARK || currentSpeed == 0.0",
        );
        let average = query_def(&checked, "getAverageSpeed");
        let kinds_and_sources: Vec<(i32, &str)> = average
            .contracts
            .iter()
            .map(|contract| (contract.kind, contract.source.as_str()))
            .collect();
        assert_eq!(
            kinds_and_sources,
            [
                (v2::ContractKind::Require as i32, "window > 0ms"),
                (v2::ContractKind::Ensure as i32, "result >= 0.0"),
            ],
        );
    }

    #[test]
    fn appendix_a_contracts_lower_observer_stubs() {
        // Task 12: every clause of the Appendix A interface is an addressable
        // observer stub — the reads it resolves plus the positional id that
        // observer tooling addresses it by. A signal read is canonical
        // `Interface.signalName`; a parameter read is the bare parameter name.
        let checked = check_appendix_a();
        assert_eq!(
            observer_stubs(&checked, "setGear"),
            [(
                "VehicleStatus.setGear.require[0]",
                vec!["VehicleStatus.currentSpeed"],
                vec!["position"],
                false,
            )],
        );
        assert_eq!(
            observer_stubs(&checked, "getAverageSpeed"),
            [
                (
                    "VehicleStatus.getAverageSpeed.require[0]",
                    vec![],
                    vec!["window"],
                    false,
                ),
                (
                    "VehicleStatus.getAverageSpeed.ensure[0]",
                    vec![],
                    vec![],
                    true,
                ),
            ],
        );
    }

    #[test]
    fn appendix_a_timing_resolves_concrete_bounds() {
        // Task 9 resolves every `@` annotation to exact microsecond bounds
        // (ADR-0008 decision 12): strict periodic stores the period in both
        // bounds; a range keeps each explicit bound.
        let checked = check_appendix_a();
        assert_eq!(
            signal_def(&checked, "currentSpeed").timing,
            Some(v2::Timing {
                mode: v2::TimingMode::StrictPeriodic as i32,
                min_us: Some("10000".to_string()),
                max_us: Some("10000".to_string()),
                default_applied: false,
            }),
            "@10ms lowers as a strict period with both bounds 10000us",
        );
        assert_eq!(
            signal_def(&checked, "engineTemp").timing,
            Some(v2::Timing {
                mode: v2::TimingMode::Range as i32,
                min_us: Some("20000".to_string()),
                max_us: Some("100000".to_string()),
                default_applied: false,
            }),
            "@[20ms..100ms] lowers as a range",
        );
        assert_eq!(
            event_def(&checked, "doorOpened").timing,
            Some(v2::Timing {
                mode: v2::TimingMode::Range as i32,
                min_us: Some("50000".to_string()),
                max_us: Some("500000".to_string()),
                default_applied: false,
            }),
            "@[50ms..500ms] lowers as a range on an event",
        );
    }

    #[test]
    fn ridl_100_untimed_signal_applies_the_default_with_the_flag() {
        // An untimed signal resolves the built-in default `[100ms..1000ms]`
        // with `default_applied` set, and draws a RIDL-100 warning naming the
        // applied bounds (ridl §9.1).
        let checked = check_ridl(
            "app",
            &format!("{PRELUDE}interface I {{\n  signal s : Speed\n}}\n"),
        );
        assert_eq!(codes(&checked), vec!["RIDL-100"]);
        assert_eq!(checked.diagnostics[0].severity, Severity::Warning);
        // The IR carries microseconds; the message does not. It names the
        // applied default in the units a `[defaults].timing` is written in.
        assert!(
            checked.diagnostics[0].message.contains("`@[100ms..1s]`"),
            "RIDL-100 must name the applied bounds as durations, got {:?}",
            checked.diagnostics[0].message,
        );
        assert_eq!(
            signal_def(&checked, "s").timing,
            Some(v2::Timing {
                mode: v2::TimingMode::Range as i32,
                min_us: Some("100000".to_string()),
                max_us: Some("1000000".to_string()),
                default_applied: true,
            }),
        );
    }

    #[test]
    fn fractional_durations_report_and_never_unset_a_written_bound_in_ir() {
        // The T9 review regression, asserted on the lowered IR: the lexer
        // merges a FloatNumber with a time atom, so a fractional duration
        // reaches the checker. Each case must draw a diagnostic AND keep every
        // bound the source wrote — a dropped min/max would be an invisible
        // contract change for `ridl diff` (ADR-0008 d12).
        let strict = check_ridl(
            "app",
            &format!("{PRELUDE}interface I {{\n  signal s : Speed @1.5ms\n}}\n"),
        );
        assert_eq!(codes(&strict), vec!["FORM-102"]);
        assert_eq!(
            signal_def(&strict, "s").timing,
            Some(v2::Timing {
                mode: v2::TimingMode::StrictPeriodic as i32,
                min_us: Some("1500".to_string()),
                max_us: Some("1500".to_string()),
                default_applied: false,
            }),
        );

        let low = check_ridl(
            "app",
            &format!("{PRELUDE}interface I {{\n  signal s : Speed @[1.5ms..100ms]\n}}\n"),
        );
        assert_eq!(codes(&low), vec!["FORM-102"]);
        assert_eq!(
            signal_def(&low, "s").timing,
            Some(v2::Timing {
                mode: v2::TimingMode::Range as i32,
                min_us: Some("1500".to_string()),
                max_us: Some("100000".to_string()),
                default_applied: false,
            }),
            "the rate floor must survive",
        );

        let high = check_ridl(
            "app",
            &format!("{PRELUDE}interface I {{\n  signal s : Speed @[20ms..2.5s]\n}}\n"),
        );
        assert_eq!(codes(&high), vec!["FORM-102"]);
        assert_eq!(
            signal_def(&high, "s").timing,
            Some(v2::Timing {
                mode: v2::TimingMode::Range as i32,
                min_us: Some("20000".to_string()),
                max_us: Some("2500000".to_string()),
                default_applied: false,
            }),
            "the staleness bound must survive",
        );

        // `0.0ms` is both an illegal form (FORM-102) and a zero value
        // (RIDL-102) — it must no longer escape the zero rule.
        let zero = check_ridl(
            "app",
            &format!("{PRELUDE}interface I {{\n  signal s : Speed @0.0ms\n}}\n"),
        );
        assert!(codes(&zero).contains(&"FORM-102"), "got {:?}", codes(&zero));
        assert!(codes(&zero).contains(&"RIDL-102"), "got {:?}", codes(&zero));
        assert_eq!(
            signal_def(&zero, "s").timing,
            Some(v2::Timing {
                mode: v2::TimingMode::StrictPeriodic as i32,
                min_us: Some("0".to_string()),
                max_us: Some("0".to_string()),
                default_applied: false,
            }),
        );
    }

    #[test]
    fn ridl_100_anchors_on_each_untimed_interaction() {
        // The T9 review fix: the default-applied warning points at the
        // interaction that received the default, so N untimed interactions
        // yield N navigable warnings rather than N carets on byte 0.
        let text =
            format!("{PRELUDE}interface I {{\n  signal alpha : Speed\n  event beta : Speed\n}}\n");
        let checked = check_ridl("app", &text);
        let checked = without_missing_docs(checked);
        assert_eq!(codes(&checked), vec!["RIDL-100", "RIDL-100"]);

        let spans: Vec<&str> = checked
            .diagnostics
            .iter()
            .map(|diagnostic| {
                let range = diagnostic.primary.range;
                &text[usize::from(range.start())..usize::from(range.end())]
            })
            .collect();
        assert_eq!(
            spans,
            vec!["alpha", "beta"],
            "each RIDL-100 anchors on its own interaction name",
        );
    }

    #[test]
    fn a_configured_package_default_applies_to_untimed_signals() {
        // The package `[defaults].timing` resolves the bounds of an untimed
        // signal (ridl §9.1) — the raw string parses in the checker.
        let mut db = RidlDatabase::default();
        let std = std_package(&mut db);
        let pkg = ridl_package_with_default(
            &db,
            "app",
            &format!("{PRELUDE}interface I {{\n  signal s : Speed\n}}\n"),
            timing_default("[50ms..2s]"),
        );
        let ws = Workspace::new(&db, vec![pkg], BTreeMap::new());
        let checked = check_package(&db, ws, pkg, std);
        assert_eq!(codes(&checked), vec!["RIDL-100"]);
        assert_eq!(
            signal_def(&checked, "s").timing,
            Some(v2::Timing {
                mode: v2::TimingMode::Range as i32,
                min_us: Some("50000".to_string()),
                max_us: Some("2000000".to_string()),
                default_applied: true,
            }),
            "the configured `[50ms..2s]` resolves to 50000us..2000000us",
        );
    }

    #[test]
    fn mani_009_on_a_malformed_default_timing_string() {
        // A malformed `[defaults].timing` is MANI-009, spanning the package's
        // first file; the built-in default is the fallback so signals still
        // resolve (ridl §9.1, ADR-0008 decision 13).
        let mut db = RidlDatabase::default();
        let std = std_package(&mut db);
        let pkg = ridl_package_with_default(
            &db,
            "app",
            &format!("{PRELUDE}interface I {{\n  signal s : Speed @10ms\n}}\n"),
            timing_default("fast"),
        );
        let ws = Workspace::new(&db, vec![pkg], BTreeMap::new());
        let checked = check_package(&db, ws, pkg, std);
        assert_eq!(codes(&checked), vec!["MANI-009"]);
        assert_eq!(checked.diagnostics[0].severity, Severity::Error);
        assert!(
            checked.diagnostics[0]
                .message
                .contains("`[defaults].timing`"),
            "MANI-009 must name the manifest key, got {:?}",
            checked.diagnostics[0].message,
        );
        // The strict-periodic signal still lowers with concrete bounds.
        assert_eq!(
            signal_def(&checked, "s").timing.as_ref().unwrap().min_us,
            Some("10000".to_string()),
        );
    }

    #[test]
    fn mani_009_on_a_negative_default_timing_bound() {
        // driftsys/ridl#356: a configured `[defaults].timing` with a negative
        // bound is rejected by `parse_default_timing` the same as any other
        // malformed string — MANI-009, with the built-in default
        // `[100ms..1000ms]` as the fallback. The untimed event resolves to
        // that fallback, not to the written negative bound.
        let mut db = RidlDatabase::default();
        let std = std_package(&mut db);
        let pkg = ridl_package_with_default(
            &db,
            "app",
            &format!("{PRELUDE}interface I {{\n  event e : Speed\n}}\n"),
            timing_default("[-100ms..2000ms]"),
        );
        let ws = Workspace::new(&db, vec![pkg], BTreeMap::new());
        let checked = check_package(&db, ws, pkg, std);
        assert_eq!(codes(&checked), vec!["MANI-009", "RIDL-100"]);
        assert_eq!(checked.diagnostics[0].severity, Severity::Error);
        assert!(
            checked.diagnostics[0]
                .message
                .contains("`[defaults].timing`"),
            "MANI-009 must name the manifest key, got {:?}",
            checked.diagnostics[0].message,
        );
        assert!(
            checked.diagnostics[0].message.contains("greater than zero"),
            "MANI-009 must give the reason, got {:?}",
            checked.diagnostics[0].message,
        );
        // The untimed event lowers with the built-in fallback bounds — no
        // negative bound reaches the IR.
        assert_eq!(
            event_def(&checked, "e").timing,
            Some(v2::Timing {
                mode: v2::TimingMode::Range as i32,
                min_us: Some("100000".to_string()),
                max_us: Some("1000000".to_string()),
                default_applied: true,
            }),
        );
    }

    /// The command or query of an interaction, by name.
    fn rpc_timing(checked: &CheckedPackage, name: &str) -> Option<v2::Timing> {
        match interaction(checked, name).kind.as_ref() {
            Some(v2::decl::Kind::CommandDef(command)) => command.timing.clone(),
            Some(v2::decl::Kind::QueryDef(query)) => query.timing.clone(),
            other => panic!("expected a command or query, got {other:?}"),
        }
    }

    /// Declared RPC bounds lower into the IR on both kinds, and an undeclared
    /// bound takes the built-in default for its kind (ridl §9.3): the bare
    /// command lowers `[..1s]` and the bare query `[..3s]`, each marked
    /// `default_applied` and each drawing RIDL-112.
    #[test]
    fn rpc_bounds_lower_into_the_ir_and_absent_takes_the_default() {
        let checked = check_ridl(
            "app",
            &format!(
                "{PRELUDE}interface I {{\n  command c(p: Speed) @[20ms..50ms]\n  query q(): Speed @[..100ms]\n  command bare()\n  query bareQ(): Speed\n}}\n"
            ),
        );
        assert_eq!(
            codes(&checked),
            vec!["RIDL-112", "RIDL-112"],
            "only the bare command and the bare query warn"
        );

        let timing = rpc_timing(&checked, "c").expect("declared bounds lower");
        assert_eq!(timing.mode, v2::TimingMode::Range as i32);
        assert_eq!(timing.min_us.as_deref(), Some("20000"));
        assert_eq!(timing.max_us.as_deref(), Some("50000"));
        assert!(!timing.default_applied, "a written range is not defaulted");

        let timing = rpc_timing(&checked, "q").expect("declared bounds lower");
        assert_eq!(timing.min_us, None, "the half-open throttle stays unset");
        assert_eq!(timing.max_us.as_deref(), Some("100000"));
        assert!(!timing.default_applied, "a written `max` is not defaulted");

        let timing = rpc_timing(&checked, "bare").expect("the default lowers");
        assert_eq!(timing.min_us, None);
        assert_eq!(timing.max_us.as_deref(), Some("1000000"));
        assert!(timing.default_applied);

        let timing = rpc_timing(&checked, "bareQ").expect("the default lowers");
        assert_eq!(timing.min_us, None);
        assert_eq!(timing.max_us.as_deref(), Some("3000000"));
        assert!(timing.default_applied);
    }

    /// An RPC annotation that keeps a readable minimum but did not parse
    /// whole draws FORM-101 from the parser, and the checker draws no
    /// RIDL-101 or RIDL-108 from the maximum the default supplied: under the
    /// built-in defaults (`[..1s]` for a command, `[..3s]` for a query) each
    /// minimum here is longer than or equal to that maximum. The minimum
    /// stays written and the maximum is the default's.
    #[test]
    fn unreadable_rpc_range_draws_no_ridl_101_or_108_from_the_default_maximum() {
        let source = format!(
            "{PRELUDE}interface I {{\n  query q(): Speed @[5s 10s]\n  command c(p: Speed) @[5s..10xs]\n  command e(p: Speed) @[1s..10xs]\n}}\n"
        );
        let parse = ridl_syntax::parse(&source, ridl_syntax::Profile::Ridl);
        let parse_codes: Vec<&str> = parse.errors().iter().map(|error| error.code).collect();
        assert!(
            !parse_codes.is_empty() && parse_codes.iter().all(|code| *code == "FORM-101"),
            "{parse_codes:?}"
        );
        let checked = check_ridl("app", &source);
        assert_eq!(codes(&checked), Vec::<&str>::new());
        for (name, min, max) in [
            ("q", "5000000", "3000000"),
            ("c", "5000000", "1000000"),
            ("e", "1000000", "1000000"),
        ] {
            let timing = rpc_timing(&checked, name).expect("the range lowers");
            assert_eq!(timing.min_us.as_deref(), Some(min), "{name}: min");
            assert_eq!(timing.max_us.as_deref(), Some(max), "{name}: max");
            assert!(timing.default_applied, "{name}");
        }
    }

    /// A package `[defaults].command_timing` and `[defaults].query_timing`
    /// replace the built-ins for the untimed members of their kind.
    #[test]
    fn package_command_and_query_defaults_apply() {
        let mut db = RidlDatabase::default();
        let std = std_package(&mut db);
        let pkg = ridl_package_with_default(
            &db,
            "app",
            &format!("{PRELUDE}interface I {{\n  command c()\n  query q(): Speed\n}}\n"),
            TimingDefaults {
                command_timing: Some("[..250ms]".to_string()),
                query_timing: Some("[..20ms]".to_string()),
                ..Default::default()
            },
        );
        let ws = Workspace::new(&db, vec![pkg], BTreeMap::new());
        let checked = check_package(&db, ws, pkg, std);
        assert_eq!(codes(&checked), vec!["RIDL-112", "RIDL-112"]);
        let command = rpc_timing(&checked, "c").expect("defaulted");
        assert_eq!(command.max_us.as_deref(), Some("250000"));
        assert!(command.default_applied);
        let query = rpc_timing(&checked, "q").expect("defaulted");
        assert_eq!(query.max_us.as_deref(), Some("20000"));
        assert!(query.default_applied);
    }

    /// Checks one package whose untimed command, query and signal each take
    /// a default, with the given `[defaults]`.
    fn check_with_rpc_defaults(defaults: TimingDefaults) -> CheckedPackage {
        let mut db = RidlDatabase::default();
        let std = std_package(&mut db);
        let pkg = ridl_package_with_default(
            &db,
            "app",
            &format!(
                "{PRELUDE}interface I {{\n  command c()\n  query q(): Speed\n  signal s : Speed\n}}\n"
            ),
            defaults,
        );
        let ws = Workspace::new(&db, vec![pkg], BTreeMap::new());
        check_package(&db, ws, pkg, std)
    }

    /// The MANI-009 diagnostics of a checked package.
    fn mani_009s(checked: &CheckedPackage) -> Vec<&Diagnostic> {
        checked
            .diagnostics
            .iter()
            .filter(|diagnostic| diagnostic.code == DiagCode::MANI_009)
            .collect()
    }

    /// A malformed `[defaults].command_timing` is one MANI-009 naming that
    /// key; the command falls back to the built-in `[..1s]`, and the valid
    /// `query_timing` and the signal `timing` are unaffected.
    #[test]
    fn mani_009_on_a_malformed_command_timing() {
        let checked = check_with_rpc_defaults(TimingDefaults {
            command_timing: Some("[10ms..]".to_string()),
            query_timing: Some("[..20ms]".to_string()),
            ..Default::default()
        });
        let errors = mani_009s(&checked);
        assert_eq!(errors.len(), 1, "{:?}", checked.diagnostics);
        assert!(
            errors[0].message.contains("`[defaults].command_timing`"),
            "MANI-009 must name the key, got {:?}",
            errors[0].message,
        );
        let fallback = rpc_timing(&checked, "c").unwrap();
        assert_eq!(
            fallback.max_us.as_deref(),
            Some("1000000"),
            "the command falls back to the built-in"
        );
        assert_eq!(
            fallback.min_us, None,
            "the command built-in has no min, unlike the signal built-in",
        );
        assert_eq!(
            rpc_timing(&checked, "q").unwrap().max_us.as_deref(),
            Some("20000"),
            "the valid query default applies",
        );
        let signal = signal_def(&checked, "s").timing.clone().unwrap();
        assert_eq!(signal.min_us.as_deref(), Some("100000"));
        assert_eq!(signal.max_us.as_deref(), Some("1000000"));
    }

    /// The symmetric case: a malformed `[defaults].query_timing`.
    #[test]
    fn mani_009_on_a_malformed_query_timing() {
        let checked = check_with_rpc_defaults(TimingDefaults {
            command_timing: Some("[..250ms]".to_string()),
            query_timing: Some("[10ms..]".to_string()),
            ..Default::default()
        });
        let errors = mani_009s(&checked);
        assert_eq!(errors.len(), 1, "{:?}", checked.diagnostics);
        assert!(
            errors[0].message.contains("`[defaults].query_timing`"),
            "MANI-009 must name the key, got {:?}",
            errors[0].message,
        );
        assert_eq!(
            rpc_timing(&checked, "c").unwrap().max_us.as_deref(),
            Some("250000"),
            "the valid command default applies",
        );
        let fallback = rpc_timing(&checked, "q").unwrap();
        assert_eq!(
            fallback.max_us.as_deref(),
            Some("3000000"),
            "the query falls back to the built-in"
        );
        assert_eq!(
            fallback.min_us, None,
            "the query built-in has no min, unlike the signal built-in",
        );
        let signal = signal_def(&checked, "s").timing.clone().unwrap();
        assert_eq!(signal.min_us.as_deref(), Some("100000"));
        assert_eq!(signal.max_us.as_deref(), Some("1000000"));
    }

    #[test]
    fn inline_fallible_return_lowers_as_return_type_fallible() {
        // The corpus variant of Appendix A's getFaultPage: the inline
        // `FaultPage | DiagError` form (gf §6.1) lowers as
        // `ReturnType.fallible` with both arms canonical.
        let checked = check_ridl(
            "app",
            "package app\nstruct FaultPage {\n  count : integer [0..64]\n}\nerror enum DiagError {\n  STORAGE_BUSY = 0\n}\ninterface I {\n  query getFaultPage(): FaultPage | DiagError @[..50ms]\n}\n",
        );
        assert!(codes(&checked).is_empty(), "got: {:?}", checked.diagnostics);
        let query = query_def(&checked, "getFaultPage");
        let Some(v2::return_type::Kind::Fallible(fallible)) =
            &query.return_type.as_ref().unwrap().kind
        else {
            panic!("the inline T | E return did not lower as fallible");
        };
        assert_eq!(fallible.ok, "FaultPage");
        assert_eq!(fallible.err, "DiagError");
    }

    // --- errors-as-data: inline `T | E` semantics (task 10) ----------

    /// A clean fallible-return vocabulary: a success struct, an error enum, a
    /// param type, and a non-error scalar for the arm-rule tests.
    const FALLIBLE_VOCAB: &str = "package app\nstruct CalReport {\n  count : integer [0..64]\n}\nerror enum CalError {\n  SENSOR_UNAVAILABLE = 0\n}\ntype Axle: integer [0..3]\ntype Speed: km/h [0.0..300.0 step 0.5]\n";

    #[test]
    fn fallible_query_checks_clean_and_lowers_canonical_arms() {
        // gf §6.1: `query calibrate(axle: Axle): CalReport | CalError` — a
        // non-error left arm, exactly one error right arm — checks clean and
        // lowers as `ReturnType.fallible` with both arms canonical.
        let checked = check_ridl(
            "app",
            &format!(
                "{FALLIBLE_VOCAB}interface I {{\n  query calibrate(axle: Axle): CalReport | CalError @[..50ms]\n}}\n"
            ),
        );
        assert!(codes(&checked).is_empty(), "got: {:?}", checked.diagnostics);
        let query = query_def(&checked, "calibrate");
        let Some(v2::return_type::Kind::Fallible(fallible)) =
            &query.return_type.as_ref().unwrap().kind
        else {
            panic!("calibrate did not lower as fallible");
        };
        assert_eq!(fallible.ok, "CalReport");
        assert_eq!(fallible.err, "CalError");
        // ADR-0008 decision 4: the transport identity is not stored — a
        // consumer derives it from the interface, the ordinal, and the arms.
        let decl = interaction(&checked, "calibrate");
        assert_eq!(
            v2::fallible_transport_identity("I", decl.ordinal, fallible),
            "I#1:CalReport|CalError",
        );
    }

    #[test]
    fn fallible_arm_err_lowers_cross_package_canonical() {
        // The IR JSON shows `"fallible": { "ok": "CalReport", "err":
        // "veh.common.CalError" }` — a same-package success arm bare, a
        // cross-package error arm fully qualified.
        let mut db = RidlDatabase::default();
        let std = std_package(&mut db);
        let common = package(
            &db,
            "veh.common",
            "package veh.common\nerror enum CalError {\n  SENSOR_UNAVAILABLE = 0\n}\n",
        );
        let app = ridl_package(
            &db,
            "app",
            "package app\nimport veh.common.CalError\nstruct CalReport {\n  count : integer [0..64]\n}\ntype Axle: integer [0..3]\ninterface I {\n  query calibrate(axle: Axle): CalReport | CalError @[..50ms]\n}\n",
        );
        let ws = Workspace::new(&db, vec![app, common], BTreeMap::new());
        let checked = check_package(&db, ws, app, std);
        assert!(codes(&checked).is_empty(), "got: {:?}", checked.diagnostics);
        let query = query_def(&checked, "calibrate");
        let Some(v2::return_type::Kind::Fallible(fallible)) =
            &query.return_type.as_ref().unwrap().kind
        else {
            panic!("calibrate did not lower as fallible");
        };
        assert_eq!(fallible.ok, "CalReport");
        assert_eq!(fallible.err, "veh.common.CalError");
        let json =
            v2::to_json_pretty(&checked.ir).expect("the checked package serializes as IR JSON");
        assert!(
            json.contains("\"ok\": \"CalReport\"")
                && json.contains("\"err\": \"veh.common.CalError\""),
            "IR JSON must show the canonical fallible arms; got:\n{json}",
        );
    }

    #[test]
    fn swapped_arms_success_arm_is_error_draws_ridl_303() {
        // `CalError | CalReport` — the error arm written first. Exactly one
        // RIDL-303 naming the arm-order mistake; the non-error right arm is not
        // separately reported.
        let checked = check_ridl(
            "app",
            &format!(
                "{FALLIBLE_VOCAB}interface I {{\n  query calibrate(axle: Axle): CalError | CalReport @[..50ms]\n}}\n"
            ),
        );
        assert_eq!(codes(&checked), vec!["RIDL-303"]);
        assert!(
            checked.diagnostics[0].message.contains("success arm")
                && checked.diagnostics[0].message.contains("is an error type"),
            "got: {}",
            checked.diagnostics[0].message,
        );
    }

    #[test]
    fn right_arm_not_error_draws_ridl_303() {
        // `CalReport | Speed` — the right arm is a non-error type. RIDL-303
        // with the gf §6.1 wording.
        let checked = check_ridl(
            "app",
            &format!(
                "{FALLIBLE_VOCAB}interface I {{\n  query calibrate(axle: Axle): CalReport | Speed @[..50ms]\n}}\n"
            ),
        );
        assert_eq!(codes(&checked), vec!["RIDL-303"]);
        assert!(
            checked.diagnostics[0]
                .message
                .contains("is not an error type"),
            "got: {}",
            checked.diagnostics[0].message,
        );
    }

    #[test]
    fn bare_error_type_return_draws_ridl_303() {
        // `query f(): CalError` — a bare error type has no success path.
        let checked = check_ridl(
            "app",
            &format!(
                "{FALLIBLE_VOCAB}interface I {{\n  query calibrate(axle: Axle): CalError @[..50ms]\n}}\n"
            ),
        );
        assert_eq!(codes(&checked), vec!["RIDL-303"]);
        // It still lowers honestly as a named value (the shape is representable).
        let query = query_def(&checked, "calibrate");
        assert!(matches!(
            &query.return_type.as_ref().unwrap().kind,
            Some(v2::return_type::Kind::Value(_)),
        ));
    }

    #[test]
    fn both_arms_error_draws_ridl_303() {
        // `CalError | CalError` — the success (left) arm is an error type.
        let checked = check_ridl(
            "app",
            &format!(
                "{FALLIBLE_VOCAB}interface I {{\n  query calibrate(axle: Axle): CalError | CalError @[..50ms]\n}}\n"
            ),
        );
        assert_eq!(codes(&checked), vec!["RIDL-303"]);
        assert!(
            checked.diagnostics[0].message.contains("success arm"),
            "got: {}",
            checked.diagnostics[0].message,
        );
    }

    #[test]
    fn primitive_query_return_draws_form_102() {
        // driftsys/ridl#356: `return_type` admits a `type_ref`, and a primitive
        // keyword is not one (ridl Appendix C). The return position draws the
        // code its parameter sibling draws, FORM-102, naming the keyword — not
        // TYPL-011 "unknown type name". It still lowers the written keyword
        // as a named value (honest lowering).
        for keyword in ["boolean", "integer", "float", "string", "bytes"] {
            let source = format!(
                "{FALLIBLE_VOCAB}interface I {{\n  query read(axle: Axle): {keyword} @[..50ms]\n}}\n"
            );
            let checked = check_ridl("app", &source);
            assert_eq!(codes(&checked), vec!["FORM-102"], "{keyword}");
            let message = &checked.diagnostics[0].message;
            assert!(
                message.contains(&format!("`{keyword}`")),
                "{keyword}: got {message}",
            );
            assert!(
                message.contains("a query return is a named type") && message.contains("ridl §7.1"),
                "{keyword}: must cite the bare-return rule, got {message}",
            );
            let range = checked.diagnostics[0].primary.range;
            assert_eq!(
                &source[usize::from(range.start())..usize::from(range.end())],
                keyword,
                "{keyword}: the span must cover exactly the keyword",
            );
            let query = query_def(&checked, "read");
            let Some(v2::return_type::Kind::Value(value)) =
                &query.return_type.as_ref().unwrap().kind
            else {
                panic!("{keyword}: the return must lower as a value");
            };
            assert_eq!(
                value.kind,
                Some(v2::field_type::Kind::Named(keyword.to_string())),
            );
        }
    }

    #[test]
    fn primitive_fallible_arm_draws_form_102() {
        // driftsys/ridl#356: both arms of `T | E` are `type_ref`s (ridl
        // Appendix C), so a primitive keyword in either arm draws FORM-102
        // naming it, and only that — no RIDL-303 on top of it. Each row is
        // (the written arms, the keywords expected to draw FORM-102 in
        // diagnostic order, the lowered `ok` arm, the lowered `err` arm).
        for (arms, keywords, ok, err) in [
            ("string | CalError", vec!["string"], "string", "CalError"),
            (
                "CalReport | integer",
                vec!["integer"],
                "CalReport",
                "integer",
            ),
            (
                "boolean | float",
                vec!["boolean", "float"],
                "boolean",
                "float",
            ),
        ] {
            let source = format!(
                "{FALLIBLE_VOCAB}interface I {{\n  query calibrate(axle: Axle): {arms} @[..50ms]\n}}\n"
            );
            let checked = check_ridl("app", &source);
            assert_eq!(codes(&checked), vec!["FORM-102"; keywords.len()], "{arms}");
            for (index, keyword) in keywords.iter().enumerate() {
                let message = &checked.diagnostics[index].message;
                assert!(
                    message.contains(&format!("`{keyword}`")),
                    "{arms}: got {message}",
                );
                assert!(
                    message.contains("each arm of an inline `T | E`")
                        && message.contains("ridl §10.1"),
                    "{arms}: must cite the arm rule, got {message}",
                );
                let range = checked.diagnostics[index].primary.range;
                assert_eq!(
                    &source[usize::from(range.start())..usize::from(range.end())],
                    *keyword,
                    "{arms}: diagnostic {index} span must cover exactly the keyword",
                );
            }
            let query = query_def(&checked, "calibrate");
            let Some(v2::return_type::Kind::Fallible(fallible)) =
                &query.return_type.as_ref().unwrap().kind
            else {
                panic!("{arms}: calibrate did not lower as fallible");
            };
            assert_eq!(fallible.ok, ok, "{arms}");
            assert_eq!(fallible.err, err, "{arms}");
        }
    }

    #[test]
    fn error_typed_param_draws_ridl_304() {
        // `command c(e: CalError)` — an error-typed parameter (warning).
        let checked = check_ridl(
            "app",
            &format!("{FALLIBLE_VOCAB}interface I {{\n  command c(e: CalError) @[..50ms]\n}}\n"),
        );
        assert_eq!(codes(&checked), vec!["RIDL-304"]);
        assert_eq!(checked.diagnostics[0].severity, Severity::Warning);
    }

    /// A result union is recognised from its arms resolved in the union's own
    /// package, not in the checked package. `veh.common.Outcome` writes its
    /// error arm as `veh.common.Fault`, an `internal` error type that
    /// `veh.common` owns, so `Outcome` is a result union and the parameter
    /// in `app` draws RIDL-304. Resolving the arm with `app` as the owner
    /// would hide `Fault` and draw nothing.
    #[test]
    fn foreign_result_union_with_a_qualified_internal_error_arm_draws_ridl_304() {
        let mut db = RidlDatabase::default();
        let std = std_package(&mut db);
        let veh = package(
            &db,
            "veh.common",
            "package veh.common\nstruct Report {\n  count : integer [0..64]\n}\ninternal error enum Fault {\n  BROKEN = 0\n}\nunion Outcome {\n  ok : Report\n  err : veh.common.Fault\n}\n",
        );
        let app = ridl_package(
            &db,
            "app",
            "package app\nimport veh.common.Outcome\ninterface I {\n  command c(o: Outcome) @[..50ms]\n}\n",
        );
        let ws = Workspace::new(&db, vec![app, veh], BTreeMap::new());
        let checked = without_missing_docs(check_package(&db, ws, app, std));
        assert_eq!(codes(&checked), vec!["RIDL-304"]);
        assert!(
            checked.diagnostics[0]
                .message
                .contains("result-union type `Outcome`"),
            "{}",
            checked.diagnostics[0].message
        );
    }

    #[test]
    fn result_union_param_draws_ridl_304() {
        // A result-union parameter also flows failure toward a provider
        // (RIDL-304, warning) — recomputed from the union's arms.
        let checked = check_ridl(
            "app",
            &format!(
                "{FALLIBLE_VOCAB}union CalOutcome {{\n  ok : CalReport\n  err : CalError\n}}\ninterface I {{\n  query q(outcome: CalOutcome): CalReport | CalError @[..50ms]\n}}\n"
            ),
        );
        assert_eq!(codes(&checked), vec!["RIDL-304"]);
        assert_eq!(checked.diagnostics[0].severity, Severity::Warning);
    }

    #[test]
    fn error_enum_stratum_2_category_draws_ridl_307() {
        // An `error` enum declaring a reserved Stratum-2 category name draws
        // RIDL-307 (warning) — checked wherever error enums lower, both
        // profiles. All four category names fire.
        for category in [
            "INVALID_VALUE",
            "PRECONDITION_FAILED",
            "CONTRACT_BROKEN",
            "UNKNOWN_INTERACTION",
        ] {
            let checked = check_ridl(
                "app",
                &format!("package app\nerror enum X {{\n  {category} = 0\n}}\n"),
            );
            assert_eq!(codes(&checked), vec!["RIDL-307"], "category `{category}`");
            assert_eq!(checked.diagnostics[0].severity, Severity::Warning);
        }
    }

    #[test]
    fn ordinary_error_enum_value_is_clean() {
        // A non-reserved value name in an error enum draws nothing.
        let checked = check_ridl(
            "app",
            "package app\nerror enum X {\n  SENSOR_UNAVAILABLE = 0\n}\n",
        );
        assert!(codes(&checked).is_empty(), "got: {:?}", checked.diagnostics);
    }

    #[test]
    fn named_result_union_return_stays_legal() {
        // gf §6.1: a named result union in return position is legal typl data
        // and lowers as `ReturnType.value`. It draws the canonical-form lint
        // (RIDL-308, task 19) — a warning steering to the inline spelling,
        // never an error, and the lowering below is unaffected by it.
        let checked = check_ridl(
            "app",
            &format!(
                "{FALLIBLE_VOCAB}union CalOutcome {{\n  ok : CalReport\n  err : CalError\n}}\ninterface I {{\n  query calibrate(axle: Axle): CalOutcome @[..50ms]\n}}\n"
            ),
        );
        assert_eq!(
            codes(&checked),
            vec!["RIDL-308"],
            "got: {:?}",
            checked.diagnostics
        );
        let query = query_def(&checked, "calibrate");
        assert_eq!(
            query.return_type.as_ref().unwrap().kind,
            Some(v2::return_type::Kind::Value(v2::FieldType {
                optional: false,
                kind: Some(v2::field_type::Kind::Named("CalOutcome".to_string())),
            })),
        );
    }

    #[test]
    fn mixed_typl_and_ridl_files_lower_both_surfaces_into_one_package() {
        let mut db = RidlDatabase::default();
        let std = std_package(&mut db);
        let typl = InputFile::new(
            &db,
            "app/types.typl".to_string(),
            "package app\ntype Speed: km/h [0.0..300.0 step 0.5]\n".to_string(),
        );
        let ridl = InputFile::new(
            &db,
            "app/contract.ridl".to_string(),
            "package app\ninterface I {\n  signal s : Speed @10ms\n}\n".to_string(),
        );
        let pkg = Package::new(
            &db,
            "app".to_string(),
            "app".to_string(),
            vec![typl, ridl],
            PackageOrigin::WorkspaceMember,
            BTreeMap::new(),
            TimingDefaults::default(),
            None,
        );
        let ws = Workspace::new(&db, vec![pkg], BTreeMap::new());
        let checked = check_package(&db, ws, pkg, std);
        let checked = without_missing_docs(checked);
        assert!(
            checked.diagnostics.is_empty(),
            "got: {:?}",
            checked.diagnostics
        );
        assert_eq!(checked.ir.decls.len(), 1, "the typl surface lowers");
        assert_eq!(checked.ir.decls[0].name, "Speed");
        assert_eq!(checked.ir.decls[0].ordinal, 0);
        assert_eq!(checked.ir.interfaces.len(), 1, "the ridl surface lowers");
        assert_eq!(signal_def(&checked, "s").payload, "Speed");
    }

    #[test]
    fn signal_declared_init_lowers_on_the_real_path() {
        // The T1 fixture coverage gap closes here: the bare `= value`
        // channel-init override (ADR-0008 decision 2) reaches
        // `SignalDef.declared_init` from real source, in canonical decimal
        // text, and `init` resolves to it. A constant reference resolves
        // through the typl const chain.
        let checked = check_ridl(
            "app",
            &format!(
                "{PRELUDE}const CRUISE = 120.0\ninterface I {{\n  signal a : Speed = 42.0 @10ms\n  signal b : Speed = CRUISE @10ms\n  signal c : Speed @10ms\n}}\n"
            ),
        );
        assert!(codes(&checked).is_empty(), "got: {:?}", checked.diagnostics);
        let a = signal_def(&checked, "a");
        assert_eq!(a.declared_init.as_deref(), Some("42"));
        assert_eq!(a.init.as_ref().unwrap().value.as_deref(), Some("42"));
        let b = signal_def(&checked, "b");
        assert_eq!(b.declared_init.as_deref(), Some("120"));
        assert_eq!(b.init.as_ref().unwrap().value.as_deref(), Some("120"));
        // No override: the payload type's own derived init rides along.
        let c = signal_def(&checked, "c");
        assert_eq!(c.declared_init, None);
        assert!(c.init.as_ref().unwrap().derivable);
    }

    #[test]
    fn interaction_doc_tags_lower_into_the_decl_envelope() {
        // The typl doc-tag scanner applied to interactions: prose body in
        // `doc`, `@labels` in `labels`, `@deprecated` in `deprecated`.
        let checked = check_ridl(
            "app",
            &format!(
                "{PRELUDE}interface I {{\n  /// Current speed\n  /// @labels SAFETY(D), CAL_1\n  /// @deprecated \"use speedV2\"\n  signal speed : Speed @10ms\n}}\n"
            ),
        );
        assert!(codes(&checked).is_empty(), "got: {:?}", checked.diagnostics);
        let decl = interaction(&checked, "speed");
        assert_eq!(decl.doc, "Current speed");
        assert_eq!(decl.labels, ["SAFETY(D)", "CAL_1"]);
        assert_eq!(decl.deprecated.as_deref(), Some("use speedV2"));
        // Interactions carry no visibility and no error modifier.
        assert_eq!(decl.visibility, v2::Visibility::Unspecified as i32);
        assert!(!decl.is_error);
    }

    #[test]
    fn payload_lowers_the_canonical_reference_never_the_alias() {
        let mut db = RidlDatabase::default();
        let std = std_package(&mut db);
        let veh = package(
            &db,
            "veh.common",
            "package veh.common\ntype Speed: km/h [0.0..300.0 step 0.5]\n",
        );
        let app = ridl_package(
            &db,
            "app",
            "package app\nimport veh.common.Speed as Velocity\ninterface I {\n  signal s : Velocity @10ms\n}\n",
        );
        let ws = Workspace::new(&db, vec![app, veh], BTreeMap::new());
        let checked = check_package(&db, ws, app, std);
        let checked = without_missing_docs(checked);
        assert!(
            checked.diagnostics.is_empty(),
            "got: {:?}",
            checked.diagnostics
        );
        assert_eq!(signal_def(&checked, "s").payload, "veh.common.Speed");
    }

    #[test]
    fn ridl_402_duplicate_lowers_first_wins_into_the_ir() {
        let checked = check_ridl(
            "app",
            &format!(
                "{PRELUDE}interface I {{\n  signal a : Speed @10ms\n  event a : Speed\n  query b(): Speed @[..50ms]\n}}\n"
            ),
        );
        assert_eq!(codes(&checked), vec!["RIDL-402"]);
        let walk: Vec<(&str, u32, bool)> = checked.ir.interfaces[0]
            .interactions
            .iter()
            .map(|decl| {
                (
                    decl.name.as_str(),
                    decl.ordinal,
                    matches!(decl.kind, Some(v2::decl::Kind::SignalDef(_))),
                )
            })
            .collect();
        // The losing `event a` re-declaration is excluded, holds no ordinal
        // slot, and the surviving contract stays contiguous.
        assert_eq!(walk, [("a", 1, true), ("b", 2, false)]);
    }

    // --- nameless members (parse recovery) -------------------------------

    /// The interaction `(name, ordinal)` walk of the first interface.
    fn interface_walk(checked: &CheckedPackage) -> Vec<(&str, u32)> {
        checked.ir.interfaces[0]
            .interactions
            .iter()
            .map(|decl| (decl.name.as_str(), decl.ordinal))
            .collect()
    }

    /// The interaction `(name, ordinal)` walk of the first service's inline
    /// shape.
    fn inline_walk(checked: &CheckedPackage) -> Vec<(&str, u32)> {
        let Some(v2::service_shape::Kind::Inline(inline)) = checked.ir.services[0]
            .shapes
            .first()
            .and_then(|slot| slot.kind.as_ref())
        else {
            panic!("the service must lower to an inline shape in slot 1");
        };
        inline
            .interactions
            .iter()
            .map(|decl| (decl.name.as_str(), decl.ordinal))
            .collect()
    }

    /// A member the parser recovered with no name at all (FORM-101) does not
    /// lower: an empty `Decl.name` is not a name a backend can emit. It still
    /// consumes its ordinal slot, so every later interaction keeps the ordinal
    /// its author wrote — the property that makes error recovery and the
    /// inlay hints usable.
    #[test]
    fn form_101_nameless_interaction_does_not_lower_but_holds_its_ordinal() {
        let checked = check_ridl(
            "app",
            &format!(
                "{PRELUDE}interface I {{\n  signal : Speed @10ms\n  signal after : Speed @10ms\n}}\n"
            ),
        );
        assert_eq!(interface_walk(&checked), [("after", 2)]);
    }

    /// FORM-105 — a family reserved word (`states` is a ridl clause word, so
    /// it is reserved but not an active ridl keyword) used as an interaction name.
    /// The parser holds it in an `ErrorNode` rather than a `Name`, so the
    /// member reaches the lowering nameless, exactly as FORM-101 does.
    #[test]
    fn form_105_reserved_word_interaction_does_not_lower_but_holds_its_ordinal() {
        let checked = check_ridl(
            "app",
            &format!(
                "{PRELUDE}interface I {{\n  signal states : Speed @10ms\n  signal after : Speed @10ms\n}}\n"
            ),
        );
        assert_eq!(interface_walk(&checked), [("after", 2)]);
    }

    /// The nameless-member rule is the inline service shape's too — the two
    /// lowering loops must stay behaviorally identical.
    #[test]
    fn form_101_nameless_inline_interaction_does_not_lower_but_holds_its_ordinal() {
        let checked = check_ridl(
            "app",
            &format!(
                "{PRELUDE}service B {{\n  signal : Speed @10ms\n  signal after : Speed @10ms\n}}\n"
            ),
        );
        assert_eq!(inline_walk(&checked), [("after", 2)]);
    }

    #[test]
    fn form_105_reserved_word_inline_interaction_does_not_lower_but_holds_its_ordinal() {
        let checked = check_ridl(
            "app",
            &format!(
                "{PRELUDE}service B {{\n  signal states : Speed @10ms\n  signal after : Speed @10ms\n}}\n"
            ),
        );
        assert_eq!(inline_walk(&checked), [("after", 2)]);
    }

    /// No interaction ever lowers with an empty name. A tombstone's `Decl`
    /// name is empty by design (the retired name lives in `Reserved.name`),
    /// so the sweep excludes reserved slots.
    #[test]
    fn no_nameless_interaction_reaches_the_ir() {
        for body in [
            "interface I {\n  signal : Speed @10ms\n  signal after : Speed @10ms\n}\n",
            "interface I {\n  event : Speed\n  signal after : Speed @10ms\n}\n",
            "interface I {\n  command (g: Speed)\n  signal after : Speed @10ms\n}\n",
            "interface I {\n  query (): Speed\n  signal after : Speed @10ms\n}\n",
            "interface I {\n  fixed : Speed = 1.0\n  signal after : Speed @10ms\n}\n",
            "interface I {\n  signal states : Speed @10ms\n  signal after : Speed @10ms\n}\n",
            "service B {\n  signal : Speed @10ms\n  signal after : Speed @10ms\n}\n",
            "service B {\n  signal states : Speed @10ms\n  signal after : Speed @10ms\n}\n",
        ] {
            let checked = check_ridl("app", &format!("{PRELUDE}{body}"));
            let mut interactions: Vec<&v2::Decl> = checked
                .ir
                .interfaces
                .iter()
                .flat_map(|interface| interface.interactions.iter())
                .collect();
            for service in &checked.ir.services {
                for slot in &service.shapes {
                    if let Some(v2::service_shape::Kind::Inline(inline)) = &slot.kind {
                        interactions.extend(inline.interactions.iter());
                    }
                }
            }
            for decl in interactions {
                if matches!(decl.kind, Some(v2::decl::Kind::ReservedSlot(_))) {
                    continue;
                }
                assert!(
                    !decl.name.is_empty(),
                    "an empty-named interaction reached the IR from: {body}",
                );
            }
        }
    }

    /// A service the parser recovered without a name does not lower either.
    /// A service is published at its global name, so an empty
    /// `Service.name` would publish at the empty address — the same defect
    /// class as an empty `Decl.name`, and reachable from both service forms.
    /// FORM-101 already reports it, so no second diagnostic is raised.
    #[test]
    fn form_101_nameless_service_does_not_lower() {
        for body in [
            "service {\n  signal a : Speed @10ms\n}\n",
            "interface I {\n  signal a : Speed @10ms\n}\nservice : I\n",
        ] {
            let checked = check_ridl("app", &format!("{PRELUDE}{body}"));
            assert!(
                checked.ir.services.is_empty(),
                "a nameless service reached the IR from: {body}",
            );
            // FORM-101 is the parser's, and it is merged in by
            // `ridlc::compile`; the checker adds nothing of its own.
            assert_eq!(codes(&checked), Vec::<&str>::new(), "from: {body}");
        }
    }

    /// The guard is on the empty name only — a named service still lowers,
    /// and a same-package duplicate still lowers once, first-wins.
    #[test]
    fn named_services_still_lower_first_wins() {
        let checked = check_ridl(
            "app",
            &format!(
                "{PRELUDE}service B {{\n  signal a : Speed @10ms\n}}\nservice B {{\n  signal b : Speed @10ms\n}}\n"
            ),
        );
        let names: Vec<&str> = checked
            .ir
            .services
            .iter()
            .map(|service| service.name.as_str())
            .collect();
        assert_eq!(names, ["app.B"]);
    }

    // --- services (ridl reference §14.5) --------------------------

    #[test]
    fn service_naming_an_interface_lowers_to_the_ir() {
        let checked = check_ridl(
            "app",
            &format!(
                "{PRELUDE}interface CruiseControl {{\n  signal engaged : Speed @10ms\n}}\nservice Cruise : CruiseControl\n"
            ),
        );
        assert!(codes(&checked).is_empty(), "got: {:?}", checked.diagnostics);
        assert_eq!(checked.ir.services.len(), 1);
        let service = &checked.ir.services[0];
        assert_eq!(service.name, "app.Cruise");
        assert_eq!(service.visibility, v2::Visibility::Public as i32);
        assert_eq!(
            service.shapes,
            [v2::ServiceShape {
                kind: Some(v2::service_shape::Kind::InterfaceRef(
                    "CruiseControl".to_string()
                )),
            }],
        );
    }

    #[test]
    fn ridl_141_service_names_a_type_not_an_interface() {
        let checked = check_ridl("app", &format!("{PRELUDE}service SpeedService : Speed\n"));
        assert!(
            codes(&checked).contains(&"RIDL-141"),
            "got: {:?}",
            checked.diagnostics,
        );
        // The service still lowers — a diagnostic does not suppress the shape.
        assert_eq!(checked.ir.services.len(), 1);
        assert_eq!(
            checked.ir.services[0].shapes,
            [v2::ServiceShape {
                kind: Some(v2::service_shape::Kind::InterfaceRef("Speed".to_string())),
            }],
        );
    }

    // --- the shape list (ADR-0015 decisions 12 to 18) ---------------

    /// RIDL-141 applies per shape in the list (ADR-0015 decision 18): two
    /// non-interface references draw two diagnostics, each spanning its own
    /// list element rather than one spanning the whole reference position.
    #[test]
    fn ridl_141_reports_per_shape_in_the_list() {
        let checked = check_ridl(
            "app",
            &format!("{PRELUDE}service SpeedService : Speed, Speed2\n"),
        );
        let ridl_141: Vec<&Diagnostic> = checked
            .diagnostics
            .iter()
            .filter(|diagnostic| diagnostic.code == DiagCode::RIDL_141)
            .collect();
        assert_eq!(ridl_141.len(), 2, "got: {:?}", checked.diagnostics);
        assert_ne!(
            ridl_141[0].primary.range, ridl_141[1].primary.range,
            "each diagnostic spans its own list element",
        );
    }

    /// A service composing two interfaces lowers its references in source
    /// order, each canonicalized on its own (ADR-0015 decision 12).
    #[test]
    fn a_composed_service_lowers_its_references_in_order() {
        let checked = check_ridl(
            "app",
            &format!(
                "{PRELUDE}interface DoorControl {{\n  signal locked : Speed @10ms\n}}\n\
                 interface HealthBlock {{\n  signal uptime : Speed @10ms\n}}\n\
                 service Doors : DoorControl, HealthBlock\n"
            ),
        );
        assert!(codes(&checked).is_empty(), "got: {:?}", checked.diagnostics);
        assert_eq!(
            checked.ir.services[0].shapes,
            [
                v2::ServiceShape {
                    kind: Some(v2::service_shape::Kind::InterfaceRef(
                        "DoorControl".to_string()
                    )),
                },
                v2::ServiceShape {
                    kind: Some(v2::service_shape::Kind::InterfaceRef(
                        "HealthBlock".to_string()
                    )),
                },
            ],
        );
    }

    /// RIDL-144: a member name duplicated across a service's interfaces
    /// (ADR-0015 decisions 16 and 18), including across a package boundary —
    /// the member walk reads the imported interface's defining file.
    #[test]
    fn ridl_144_duplicate_member_across_composed_interfaces() {
        let mut db = RidlDatabase::default();
        let std = std_package(&mut db);
        let common = ridl_package(
            &db,
            "veh.common",
            "package veh.common\ntype Flag: boolean\ninterface DiagBlock {\n  signal status : Flag @[1s..10s]\n}\n",
        );
        let body = ridl_package(
            &db,
            "veh.body",
            "package veh.body\nimport veh.common.DiagBlock\ntype Flag: boolean\n\
             interface DoorControl {\n  signal status : Flag @[1s..10s]\n}\n\
             service Doors : DoorControl, DiagBlock\n",
        );
        let ws = Workspace::new(&db, vec![common, body], BTreeMap::new());

        let checked = check_package(&db, ws, body, std);
        assert_eq!(codes(&checked), vec!["RIDL-144"]);
        assert!(
            checked.diagnostics[0].message.contains("`status`"),
            "the message names the colliding member, got: {}",
            checked.diagnostics[0].message
        );
        // Both shapes still lower — the error blocks emission, not lowering.
        assert_eq!(checked.ir.services[0].shapes.len(), 2);
    }

    /// RIDL-145: the same interface named twice in one service (ADR-0015
    /// decision 18). The duplicate listing is dropped and holds no slot —
    /// RIDL-402's first-wins rule one level up — and RIDL-144 stays silent,
    /// so the mistake is one diagnostic rather than one per member.
    #[test]
    fn ridl_145_same_interface_twice_drops_the_duplicate_listing() {
        let checked = check_ridl(
            "app",
            &format!(
                "{PRELUDE}interface DoorControl {{\n  signal locked : Speed @10ms\n}}\n\
                 service Doors : DoorControl, DoorControl\n"
            ),
        );
        assert_eq!(codes(&checked), vec!["RIDL-145"]);
        assert_eq!(
            checked.ir.services[0].shapes,
            [v2::ServiceShape {
                kind: Some(v2::service_shape::Kind::InterfaceRef(
                    "DoorControl".to_string()
                )),
            }],
            "the duplicate listing is dropped",
        );
    }

    /// A `reserved` entry in a service's list is a parse error, not a checker
    /// rule (lock design §9): the list is a set of interface references and
    /// holds no slot to retire. The parser ends the list at the comma before
    /// the stray keyword, so the service lowers with the references before
    /// it, and no `RIDL-14x` code is drawn.
    #[test]
    fn a_service_list_holds_no_reserved_entry() {
        let checked = check_ridl(
            "app",
            &format!(
                "{PRELUDE}interface DoorControl {{\n  signal locked : Speed @10ms\n}}\n\
                 service Doors : DoorControl, reserved LegacyDoorDiag\n"
            ),
        );
        assert!(
            codes(&checked)
                .iter()
                .all(|code| !code.starts_with("RIDL-14")),
            "no service rule fires on a stray `reserved`, got: {:?}",
            checked.diagnostics
        );
        assert_eq!(
            checked.ir.services[0].shapes,
            [v2::ServiceShape {
                kind: Some(v2::service_shape::Kind::InterfaceRef(
                    "DoorControl".to_string()
                )),
            }],
            "the list ends at the stray keyword",
        );
    }

    /// An interface with an internal duplicate — RIDL-402 in its own body —
    /// composes without a spurious RIDL-144 against itself: the member walk
    /// reads RIDL-402's first-wins survivor set, not the raw AST members.
    #[test]
    fn an_internal_duplicate_draws_no_ridl_144_against_its_own_interface() {
        let checked = check_ridl(
            "app",
            &format!(
                "{PRELUDE}interface Bad {{\n  signal x : Speed @10ms\n  signal x : Speed @10ms\n}}\n\
                 service Bad : Bad\n"
            ),
        );
        assert_eq!(codes(&checked), vec!["RIDL-402"]);
    }

    /// RIDL-143 applies per shape in the list (ADR-0015 decision 18): a
    /// service publishing two `internal` interfaces draws one diagnostic per
    /// offending element, each at its own span.
    #[test]
    fn ridl_143_reports_per_shape_in_the_list() {
        let checked = check_ridl(
            "app",
            &format!(
                "{PRELUDE}internal interface Hidden {{\n  signal a : Speed @10ms\n}}\n\
                 internal interface Secret {{\n  signal b : Speed @10ms\n}}\n\
                 service Leak : Hidden, Secret\n"
            ),
        );
        let ridl_143: Vec<&Diagnostic> = checked
            .diagnostics
            .iter()
            .filter(|diagnostic| diagnostic.code == DiagCode::RIDL_143)
            .collect();
        assert_eq!(ridl_143.len(), 2, "got: {:?}", checked.diagnostics);
        assert_ne!(
            ridl_143[0].primary.range, ridl_143[1].primary.range,
            "each diagnostic spans its own list element",
        );
    }

    /// The source of an interface `Widget` with one signal, and the checked
    /// package for `body` appended after it.
    fn check_nested(body: &str) -> CheckedPackage {
        without_missing_docs(check_ridl(
            "app",
            &format!("{PRELUDE}interface Widget {{\n  signal data : Speed @10ms\n}}\n{body}"),
        ))
    }

    #[test]
    fn nested_members_check_clean() {
        let checked = check_nested(
            "interface Screen {\n  slot0 : Widget\n  slots : [Widget; 5]\n  signal a : Speed @10ms\n}\n\
             service Doors {\n  left : Widget\n}\n",
        );
        assert_eq!(
            codes(&checked),
            Vec::<&str>::new(),
            "got: {:?}",
            checked.diagnostics
        );
    }

    #[test]
    fn nested_count_bounds_are_accepted() {
        for count in ["1", "255"] {
            let checked = check_nested(&format!(
                "interface Screen {{\n  slots : [Widget; {count}]\n}}\n"
            ));
            assert_eq!(codes(&checked), Vec::<&str>::new(), "count {count}");
        }
    }

    #[test]
    fn ridl_159_nested_interface_that_nests() {
        let checked =
            check_nested("interface Inner {\n  w : Widget\n}\ninterface Outer {\n  i : Inner\n}\n");
        assert_eq!(
            codes(&checked),
            vec!["RIDL-159"],
            "got: {:?}",
            checked.diagnostics
        );
    }

    #[test]
    fn ridl_159_reads_the_target_members_in_the_target_package() {
        let mut db = RidlDatabase::default();
        let std = std_package(&mut db);
        let widgets = ridl_package(
            &db,
            "widgets",
            "package widgets\ntype Speed: km/h [0.0..300.0 step 0.5]\n\
             interface Widget {\n  signal data : Speed @10ms\n}\n\
             interface Inner {\n  widget : Widget\n}\n",
        );
        let app = ridl_package_in_unit(
            &db,
            "widgets.app",
            "widgets",
            "package widgets.app\ninterface Outer {\n  inner : widgets.Inner\n}\n",
        );
        let ws = Workspace::new(&db, vec![widgets, app], BTreeMap::new());
        let checked = without_missing_docs(check_package(&db, ws, app, std));
        assert_eq!(
            codes(&checked),
            vec!["RIDL-159"],
            "got: {:?}",
            checked.diagnostics
        );
    }

    /// A nested member names an interface of its own unit; an interface of
    /// another unit draws RIDL-166, because `ridl diff` does not compare a
    /// remote package (ridl §14.1).
    #[test]
    fn ridl_166_a_nested_member_names_an_interface_of_another_unit() {
        let source = "package app\nimport widgets.Widget\ninterface Outer {\n  inner : Widget\n}\n";
        let widgets_text = "package widgets\ntype Speed: km/h [0.0..300.0 step 0.5]\n\
             interface Widget {\n  signal data : Speed @10ms\n}\n";
        for (unit, expected) in [("app", vec!["RIDL-166"]), ("widgets", Vec::new())] {
            let mut db = RidlDatabase::default();
            let std = std_package(&mut db);
            let widgets = ridl_package(&db, "widgets", widgets_text);
            let app = ridl_package_in_unit(&db, "app", unit, source);
            let ws = Workspace::new(&db, vec![widgets, app], BTreeMap::new());
            let checked = without_missing_docs(check_package(&db, ws, app, std));
            assert_eq!(
                codes(&checked),
                expected,
                "unit {unit}: {:?}",
                checked.diagnostics
            );
        }
    }

    #[test]
    fn ridl_159_applies_to_a_self_nesting_interface_not_ridl_160() {
        let checked = check_nested("interface Loop {\n  me : Loop\n}\n");
        assert_eq!(
            codes(&checked),
            vec!["RIDL-159"],
            "got: {:?}",
            checked.diagnostics
        );
    }

    #[test]
    fn ridl_161_timing_on_a_nested_member() {
        let checked = check_nested("interface Screen {\n  slot0 : Widget @10ms\n}\n");
        assert_eq!(
            codes(&checked),
            vec!["RIDL-161"],
            "got: {:?}",
            checked.diagnostics
        );
    }

    #[test]
    fn ridl_161_attribute_block_and_contract_clause_on_a_nested_member() {
        for block in ["[ deprecated ]", "[ require 1 < 2 ]"] {
            let checked = check_nested(&format!(
                "interface Screen {{\n  slot0 : Widget {block}\n}}\n"
            ));
            assert_eq!(
                codes(&checked),
                vec!["RIDL-161"],
                "block {block}: {:?}",
                checked.diagnostics
            );
        }
    }

    #[test]
    fn ridl_162_public_interface_nests_internal() {
        let checked = without_missing_docs(check_ridl(
            "app",
            &format!(
                "{PRELUDE}internal interface W {{\n  signal data : Speed @10ms\n}}\n\
                 interface S {{\n  w : W\n}}\n"
            ),
        ));
        assert_eq!(
            codes(&checked),
            vec!["RIDL-162"],
            "got: {:?}",
            checked.diagnostics
        );
    }

    #[test]
    fn ridl_162_inline_service_nests_internal() {
        let checked = without_missing_docs(check_ridl(
            "app",
            &format!(
                "{PRELUDE}internal interface W {{\n  signal data : Speed @10ms\n}}\n\
                 service Doors {{\n  w : W\n}}\n"
            ),
        ));
        assert_eq!(
            codes(&checked),
            vec!["RIDL-162"],
            "got: {:?}",
            checked.diagnostics
        );
    }

    #[test]
    fn an_internal_interface_may_nest_an_internal_interface() {
        let checked = without_missing_docs(check_ridl(
            "app",
            &format!(
                "{PRELUDE}internal interface W {{\n  signal data : Speed @10ms\n}}\n\
                 internal interface S {{\n  w : W\n}}\n"
            ),
        ));
        assert_eq!(
            codes(&checked),
            Vec::<&str>::new(),
            "got: {:?}",
            checked.diagnostics
        );
    }

    #[test]
    fn ridl_163_uppercase_member_name() {
        let checked = check_nested("interface S {\n  Slot0 : Widget\n}\n");
        assert_eq!(
            codes(&checked),
            vec!["RIDL-163"],
            "got: {:?}",
            checked.diagnostics
        );
    }

    #[test]
    fn ridl_164_struct_target() {
        let checked =
            check_nested("struct Point {\n  x : Speed\n}\ninterface S {\n  s : Point\n}\n");
        assert_eq!(
            codes(&checked),
            vec!["RIDL-164"],
            "got: {:?}",
            checked.diagnostics
        );
    }

    /// A member type that is an array of a primitive, of a map or of an
    /// array is RIDL-164 whatever its bound. The parser draws no count error
    /// for these forms (its own tests show that).
    #[test]
    fn ridl_164_array_with_a_range_bound_of_another_element() {
        for ty in [
            "[[Widget; 1..2]; 3]",
            "[integer; 1..4]",
            "[Speed: Widget; 1..4]",
            "[[Widget; 2]; 1..4]",
        ] {
            let checked = check_nested(&format!("interface S {{\n  s : {ty}\n}}\n"));
            assert_eq!(
                codes(&checked),
                vec!["RIDL-164"],
                "type {ty}: {:?}",
                checked.diagnostics
            );
        }
    }

    #[test]
    fn ridl_164_type_alias_primitive_and_other_type_forms() {
        for ty in [
            "Speed",
            "[Speed; 3]",
            "Widget?",
            "[Widget; 2]?",
            "[Widget: Widget; 2]",
            "(Widget, Widget)",
        ] {
            let checked = check_nested(&format!("interface S {{\n  s : {ty}\n}}\n"));
            assert_eq!(
                codes(&checked),
                vec!["RIDL-164"],
                "type {ty}: {:?}",
                checked.diagnostics
            );
        }
    }

    #[test]
    fn ridl_165_count_zero_and_256() {
        for count in ["0", "256"] {
            let checked = check_nested(&format!(
                "interface S {{\n  slots : [Widget; {count}]\n}}\n"
            ));
            assert_eq!(
                codes(&checked),
                vec!["RIDL-165"],
                "count {count}: {:?}",
                checked.diagnostics
            );
        }
    }

    #[test]
    fn a_range_count_is_a_syntax_error_and_not_ridl_165() {
        let text = format!(
            "{PRELUDE}interface Widget {{\n  signal data : Speed @10ms\n}}\ninterface S {{\n  slots : [Widget; 0..5]\n}}\n"
        );
        let parsed = ridl_syntax::parse(&text, Profile::Ridl);
        assert!(
            parsed.errors().iter().any(|error| error.code == "FORM-101"),
            "got: {:?}",
            parsed.errors()
        );
        let checked = without_missing_docs(check_ridl("app", &text));
        assert_eq!(
            codes(&checked),
            Vec::<&str>::new(),
            "got: {:?}",
            checked.diagnostics
        );
    }

    #[test]
    fn nested_member_shares_the_namespace_with_interactions() {
        let checked = check_nested("interface S {\n  a : Widget\n  signal a : Speed @10ms\n}\n");
        assert_eq!(
            codes(&checked),
            vec!["RIDL-402"],
            "got: {:?}",
            checked.diagnostics
        );
    }

    #[test]
    fn nested_member_takes_an_ordinal() {
        let checked =
            check_nested("interface S {\n  slot0 : Widget\n  signal a : Speed @10ms\n}\n");
        assert_eq!(
            codes(&checked),
            Vec::<&str>::new(),
            "got: {:?}",
            checked.diagnostics
        );
        let shape = checked
            .ir
            .interfaces
            .iter()
            .find(|interface| interface.name == "S")
            .expect("interface S lowers");
        assert_eq!(
            shape.interactions.len(),
            2,
            "the nested member lowers to its own kind"
        );
        assert_eq!(shape.interactions[0].ordinal, 1);
        assert_eq!(
            shape.interactions[1].ordinal, 2,
            "the signal follows the nested slot"
        );
    }

    /// The `NestedMember` of the member `member` of the interface `outer`.
    fn checked_nested<'a>(
        checked: &'a CheckedPackage,
        outer: &str,
        member: &str,
    ) -> &'a v2::NestedMember {
        let interface = checked
            .ir
            .interfaces
            .iter()
            .find(|interface| interface.name == outer)
            .expect("the outer interface lowers");
        let decl = interface
            .interactions
            .iter()
            .find(|decl| decl.name == member)
            .expect("the member lowers");
        match decl.kind.as_ref() {
            Some(v2::decl::Kind::NestedMember(nested)) => nested,
            other => panic!("`{member}` is not a nested member: {other:?}"),
        }
    }

    /// The numbers of the instances of one nested member, in index order.
    fn instance_numbers(checked: &CheckedPackage, outer: &str, member: &str) -> Vec<u32> {
        checked_nested(checked, outer, member)
            .instances
            .iter()
            .map(|instance| instance.number)
            .collect()
    }

    const SCREEN_SOURCE: &str = "package app\ntype Speed: km/h [0.0..300.0 step 0.5]\n\
         interface Widget {\n  signal data : Speed @10ms\n}\n";

    #[test]
    fn a_nested_member_lowers_to_the_nested_member_kind() {
        let checked =
            check_nested("interface Screen {\n  slot0 : Widget\n  slots : [Widget; 3]\n}\n");
        let named = checked_nested(&checked, "Screen", "slot0");
        assert_eq!(named.interface_ref, "Widget");
        assert_eq!(named.count, None);
        assert_eq!(named.instances.len(), 1);
        let indexed = checked_nested(&checked, "Screen", "slots");
        assert_eq!(indexed.count, Some(3));
        assert_eq!(indexed.instances.len(), 3);
        let ordinals: Vec<u32> = checked
            .ir
            .interfaces
            .iter()
            .find(|interface| interface.name == "Screen")
            .map(|interface| interface.interactions.iter().map(|d| d.ordinal).collect())
            .unwrap_or_default();
        assert_eq!(ordinals, [1, 2]);
    }

    #[test]
    fn instances_take_numbers_in_index_order() {
        let checked = check_ridl_with_lock(
            "app",
            &[(
                "screen.ridl",
                &format!("{SCREEN_SOURCE}interface Screen {{\n  slots : [Widget; 11]\n}}\n"),
            )],
            "next 1\n",
        );
        let numbers = instance_numbers(&checked, "Screen", "slots");
        assert_eq!(numbers.len(), 11);
        assert!(
            numbers.windows(2).all(|pair| pair[0] < pair[1]),
            "slots.2 before slots.10: {numbers:?}"
        );
        assert!(
            checked_nested(&checked, "Screen", "slots")
                .instances
                .iter()
                .all(|instance| instance.provisional)
        );
    }

    #[test]
    fn locked_instance_numbers_are_read_from_the_lock() {
        let checked = check_ridl_with_lock(
            "app",
            &[(
                "screen.ridl",
                &format!("{SCREEN_SOURCE}interface Screen {{\n  slot0 : Widget\n}}\n"),
            )],
            "next 20\nWidget 3\nScreen 4\nScreen.slot0 9\n",
        );
        assert_eq!(
            codes(&checked),
            Vec::<&str>::new(),
            "{:?}",
            checked.diagnostics
        );
        assert_eq!(instance_numbers(&checked, "Screen", "slot0"), vec![9]);
        assert!(!checked_nested(&checked, "Screen", "slot0").instances[0].provisional);
    }

    #[test]
    fn provisional_order_is_numeric_on_an_index_segment() {
        let key = |text: &str| LockKey::Interface(text.to_string());
        let mut keys = vec![
            key("S.slots.10"),
            key("S.slots.3"),
            key("S.slots.2"),
            key("S.slotsX"),
        ];
        sort_provisional(&mut keys);
        assert_eq!(
            keys,
            vec![
                key("S.slots.2"),
                key("S.slots.3"),
                key("S.slots.10"),
                key("S.slotsX"),
            ]
        );
    }

    #[test]
    fn a_nested_member_of_an_inline_service_shape_is_numbered_under_a_service_key() {
        let checked = check_ridl_with_lock(
            "app",
            &[(
                "doors.ridl",
                &format!("{SCREEN_SOURCE}service Doors {{\n  left : Widget\n}}\n"),
            )],
            "next 4\nWidget 1\nservice:app.Doors 2\nservice:app.Doors.left 3\n",
        );
        assert_eq!(
            codes(&checked),
            Vec::<&str>::new(),
            "{:?}",
            checked.diagnostics
        );
        let Some(v2::service_shape::Kind::Inline(inline)) =
            checked.ir.services[0].shapes[0].kind.as_ref()
        else {
            panic!("the service holds an inline shape");
        };
        let Some(v2::decl::Kind::NestedMember(nested)) = inline.interactions[0].kind.as_ref()
        else {
            panic!("the first member is the nested member");
        };
        assert_eq!(
            (nested.instances[0].number, nested.instances[0].provisional),
            (3, false)
        );
    }

    #[test]
    fn provisional_order_matches_byte_order_without_a_digit_segment() {
        let names = ["a.c", "ab.c", "a_b", "a.b.C", "a", "a1", "a.B", "Z.a"];
        let mut keys: Vec<LockKey> = names
            .iter()
            .map(|name| LockKey::Interface(name.to_string()))
            .chain(std::iter::once(LockKey::Service("a".to_string())))
            .collect();
        sort_provisional(&mut keys);
        let mut expected: Vec<(String, bool)> = names
            .iter()
            .map(|name| (name.to_string(), false))
            .chain(std::iter::once(("a".to_string(), true)))
            .collect();
        expected.sort();
        let actual: Vec<(String, bool)> = keys
            .iter()
            .map(|key| match key {
                LockKey::Interface(name) => (name.clone(), false),
                LockKey::Service(name) => (name.clone(), true),
            })
            .collect();
        assert_eq!(actual, expected);
    }

    #[test]
    fn lowering_a_count_orphans_the_removed_indexes() {
        let checked = check_ridl_with_lock(
            "app",
            &[(
                "screen.ridl",
                &format!("{SCREEN_SOURCE}interface Screen {{\n  slots : [Widget; 3]\n}}\n"),
            )],
            "next 8\nWidget 1\nScreen 2\nScreen.slots.0 3\nScreen.slots.1 4\nScreen.slots.2 5\nScreen.slots.3 6\nScreen.slots.4 7\n",
        );
        assert_eq!(codes(&checked), vec!["RIDL-409", "RIDL-409"]);
        // The two orphans are the removed indexes, on their own lock lines.
        let orphans = checked
            .diagnostics
            .iter()
            .filter(|diagnostic| diagnostic.code == DiagCode::RIDL_409);
        for (diagnostic, key) in orphans.zip(["Screen.slots.3", "Screen.slots.4"]) {
            assert!(
                diagnostic.message.contains(&format!("`{key}`")),
                "{key}: {}",
                diagnostic.message
            );
        }
    }

    #[test]
    fn a_retired_index_key_goes_on_the_outer_interfaces_package() {
        let unit = UnitFixture::new(
            "app",
            Some("next 6\ncluster.Widget 1\ncluster.Screen 2\ncluster.Screen.slots.4 5 retired\n"),
            &[
                ("app", "package app\n"),
                (
                    "app.cluster",
                    "package app.cluster\ninterface Widget {}\ninterface Screen {\n  slots : [Widget; 2]\n}\n",
                ),
            ],
        );
        let cluster = unit.check("app.cluster");
        assert!(
            cluster
                .ir
                .retired
                .iter()
                .any(|entry| entry.name == "cluster.Screen.slots.4"),
            "{:?}",
            cluster.ir.retired
        );
        assert!(unit.check("app").ir.retired.is_empty());
    }

    /// A unit with no nested member places every retired entry as it did
    /// before nested members existed: on the package its key names, else on
    /// the anchor, even when the key has the form of an instance key under a
    /// key the lock holds.
    #[test]
    fn a_unit_without_a_nested_member_keeps_retired_entries_on_the_anchor() {
        let unit = UnitFixture::new(
            "app",
            Some(
                "next 4\ncluster.Screen 1\ncluster.Screen.Legacy 2 retired\n\
                 cluster.Screen.legacy 3 retired\n",
            ),
            &[
                ("app", "package app\n"),
                ("app.cluster", "package app.cluster\ninterface Screen {}\n"),
            ],
        );
        let names = |package: &str| -> Vec<String> {
            unit.check(package)
                .ir
                .retired
                .iter()
                .map(|entry| entry.name.clone())
                .collect()
        };
        assert_eq!(
            names("app"),
            vec!["cluster.Screen.Legacy", "cluster.Screen.legacy"]
        );
        assert!(names("app.cluster").is_empty());
    }

    /// In a unit with a nested member, a retired key goes on the package of
    /// its outer key only when the lock holds the outer key, and only when
    /// its member segment is spelled as a member name (RIDL-163).
    #[test]
    fn a_retired_key_goes_on_the_outer_package_only_under_a_held_member_name() {
        let unit = UnitFixture::new(
            "app",
            Some(
                "next 8\ncluster.Widget 1\ncluster.Screen 2\ncluster.Screen.slot 3\n\
                 cluster.Gone.slot 4 retired\ncluster.Screen.Legacy 5 retired\n\
                 cluster.Screen.old 6 retired\n",
            ),
            &[
                ("app", "package app\n"),
                (
                    "app.cluster",
                    "package app.cluster\ninterface Widget {}\ninterface Screen {\n  slot : Widget\n}\n",
                ),
            ],
        );
        let names = |package: &str| -> Vec<String> {
            unit.check(package)
                .ir
                .retired
                .iter()
                .map(|entry| entry.name.clone())
                .collect()
        };
        assert_eq!(
            names("app"),
            vec!["cluster.Gone.slot", "cluster.Screen.Legacy"]
        );
        assert_eq!(names("app.cluster"), vec!["cluster.Screen.old"]);
    }

    #[test]
    fn an_instance_key_under_a_service_key_belongs_to_the_anchor() {
        let unit = UnitFixture::new(
            "app",
            Some(
                "next 5\nWidget 1\nservice:app.Doors 2\nservice:app.Doors.left 3\nservice:app.Doors.gone 4 retired\n",
            ),
            &[
                (
                    "app",
                    "package app\ninterface Widget {}\nservice Doors {\n  left : Widget\n}\n",
                ),
                ("app.cluster", "package app.cluster\n"),
            ],
        );
        assert!(
            unit.check("app")
                .ir
                .retired
                .iter()
                .any(|entry| entry.name == "service:app.Doors.gone")
        );
        assert!(unit.check("app.cluster").ir.retired.is_empty());
    }

    #[test]
    fn ridl_418_instance_key_equals_another_key() {
        let unit = UnitFixture::new(
            "app",
            None,
            &[
                ("app", "package app\n"),
                (
                    "app.cluster.Screen",
                    "package app.cluster.Screen\ninterface slot0 {}\n",
                ),
                (
                    "app.cluster",
                    "package app.cluster\ninterface Widget {}\ninterface Screen {\n  slot0 : Widget\n}\n",
                ),
            ],
        );
        let checked = unit.check("app.cluster");
        let found: Vec<&Diagnostic> = checked
            .diagnostics
            .iter()
            .filter(|diagnostic| diagnostic.code == DiagCode::RIDL_418)
            .collect();
        assert_eq!(found.len(), 1, "{:?}", checked.diagnostics);
        assert!(
            found[0].message.contains("`cluster.Screen.slot0`"),
            "{}",
            found[0].message
        );
        let source =
            "package app.cluster\ninterface Widget {}\ninterface Screen {\n  slot0 : Widget\n}\n";
        let at = source.find("slot0").expect("the member") as u32;
        assert_eq!(
            found[0].primary.range,
            TextRange::new(at.into(), (at + 5).into()),
            "reported at the member's name"
        );
        assert!(
            !codes_all(&unit.check("app.cluster.Screen")).contains(&"RIDL-418"),
            "the package of the other declaration does not report it"
        );
    }

    /// The key of an instance of an inline shape's member is a `service:`
    /// key, and RIDL-418 compares it with the other `service:` keys of the
    /// unit. The member name breaks RIDL-163 too, which is what lets the key
    /// equal the global name of a service.
    #[test]
    fn ridl_418_for_an_inline_shape_instance_key() {
        let unit = UnitFixture::new(
            "app",
            None,
            &[
                (
                    "app",
                    "package app\ninterface Widget {}\nservice Doors {\n  Left : Widget\n}\n",
                ),
                ("app.Doors", "package app.Doors\nservice Left {}\n"),
            ],
        );
        let checked = unit.check("app");
        assert!(
            checked
                .diagnostics
                .iter()
                .any(|diagnostic| diagnostic.code == DiagCode::RIDL_418
                    && diagnostic.message.contains("`service:app.Doors.Left`")),
            "{:?}",
            checked.diagnostics
        );
    }

    #[test]
    fn a_package_without_nested_members_lowers_without_the_nested_kind() {
        let checked = check_nested(
            "interface Plain {\n  signal a : Speed @10ms\n}\nservice S {\n  signal b : Speed @10ms\n}\n",
        );
        assert!(checked.ir.instances().next().is_none());
        assert!(!checked.ir.shapes().any(|shape| {
            shape
                .interface
                .interactions
                .iter()
                .any(|decl| matches!(decl.kind, Some(v2::decl::Kind::NestedMember(_))))
        }));
    }

    #[test]
    fn unknown_nested_target_draws_the_unknown_name_code() {
        let checked = check_nested("interface S {\n  x : Nope\n}\n");
        assert_eq!(
            codes(&checked),
            vec!["TYPL-011"],
            "got: {:?}",
            checked.diagnostics
        );
    }

    /// A nested member whose target does not resolve still holds its ordinal,
    /// so the interaction after it keeps its place on the wire.
    #[test]
    fn an_unresolved_nested_member_keeps_its_ordinal() {
        let checked = check_nested("interface S {\n  x : Nope\n  signal a : Speed @10ms\n}\n");
        let shape = checked
            .ir
            .interfaces
            .iter()
            .find(|interface| interface.name == "S")
            .expect("S is lowered");
        let a = shape
            .interactions
            .iter()
            .find(|decl| decl.name == "a")
            .expect("a is lowered");
        assert_eq!(a.ordinal, 2);
    }

    #[test]
    fn a_nested_interface_is_not_a_type_elsewhere() {
        // The nested form does not make an interface a payload type.
        let checked = check_nested("interface S {\n  signal a : Widget @10ms\n}\n");
        assert_eq!(
            messages(&checked),
            vec!["expected a type, but `Widget` names an interface"],
        );
    }

    #[test]
    fn service_inline_shape_lowers_to_an_anonymous_interface() {
        let checked = check_ridl(
            "app",
            &format!(
                "{PRELUDE}service Cabin {{\n  signal temperature : Speed @10ms\n  command setTarget(t: Speed) @[..50ms]\n}}\n"
            ),
        );
        assert!(codes(&checked).is_empty(), "got: {:?}", checked.diagnostics);
        assert_eq!(checked.ir.services.len(), 1);
        let Some(v2::service_shape::Kind::Inline(inline)) = checked.ir.services[0]
            .shapes
            .first()
            .and_then(|slot| slot.kind.as_ref())
        else {
            panic!("inline service must lower to an inline shape in slot 1");
        };
        // The inline interface is anonymous (ridl §14.5) with its own ordinal
        // sequence.
        assert_eq!(inline.name, "");
        assert_eq!(inline.visibility, v2::Visibility::Unspecified as i32);
        let walk: Vec<(&str, u32)> = inline
            .interactions
            .iter()
            .map(|decl| (decl.name.as_str(), decl.ordinal))
            .collect();
        assert_eq!(walk, [("temperature", 1), ("setTarget", 2)]);
    }

    #[test]
    fn service_inline_shape_runs_the_structural_pass() {
        let checked = check_ridl(
            "app",
            &format!(
                "{PRELUDE}service Cabin {{\n  signal temperature : Speed @10ms\n  signal temperature : Speed @10ms\n}}\n"
            ),
        );
        // The inline body runs the same duplicate-interaction check an
        // interface body does (RIDL-402, first-wins).
        assert_eq!(codes(&checked), vec!["RIDL-402"]);
        let Some(v2::service_shape::Kind::Inline(inline)) = checked.ir.services[0]
            .shapes
            .first()
            .and_then(|slot| slot.kind.as_ref())
        else {
            panic!("inline service must lower to an inline shape in slot 1");
        };
        assert_eq!(inline.interactions.len(), 1);
    }

    #[test]
    fn service_inline_shape_require_reads_its_sibling_signals() {
        // An inline shape IS an interface shape (ridl §14.5), so a `require`
        // on one of its interactions may read the shape's own signals exactly
        // as it may inside an `interface` body (ridl §13). Reading one is
        // clean, and it lowers as a canonical signal ref scoped to the
        // service's global name.
        let checked = check_ridl(
            "app",
            &format!(
                "{PRELUDE}service Cabin {{\n  signal temperature : Speed @10ms\n  command setTarget(t: Speed) [ require temperature < t ] @[..50ms]\n}}\n"
            ),
        );
        assert!(codes(&checked).is_empty(), "got: {:?}", checked.diagnostics);
        let Some(v2::service_shape::Kind::Inline(inline)) = checked.ir.services[0]
            .shapes
            .first()
            .and_then(|slot| slot.kind.as_ref())
        else {
            panic!("inline service must lower to an inline shape in slot 1");
        };
        let Some(v2::decl::Kind::CommandDef(set_target)) = &inline
            .interactions
            .iter()
            .find(|decl| decl.name == "setTarget")
            .expect("no `setTarget` interaction")
            .kind
        else {
            panic!("setTarget is not a command");
        };
        assert_eq!(set_target.contracts.len(), 1);
        assert_eq!(
            set_target.contracts[0].signal_refs,
            ["app.Cabin.temperature"],
        );
        assert_eq!(set_target.contracts[0].param_refs, ["t"]);
        assert_eq!(
            set_target.contracts[0].observer_id,
            "app.Cabin.setTarget.require[0]",
        );
    }

    // --- catalog/IR parity on the canonical interface reference ----------
    //
    // The catalog is the SSOT later tasks consume, so its `interface_refs`
    // must agree with the IR's on every clean program. Both cases below are
    // clean — no diagnostic on either side would reveal a divergence.

    /// A workspace-member package whose files are all `.ridl`.
    fn ridl_package_files(db: &RidlDatabase, name: &str, files: &[(&str, &str)]) -> Package {
        let inputs = files
            .iter()
            .map(|(file_name, text)| {
                InputFile::new(
                    db,
                    format!("{}/{file_name}", name.replace('.', "/")),
                    text.to_string(),
                )
            })
            .collect();
        Package::new(
            db,
            name.to_string(),
            name.to_string(),
            inputs,
            PackageOrigin::WorkspaceMember,
            BTreeMap::new(),
            TimingDefaults::default(),
            None,
        )
    }

    /// The named shape of the one service in a checked package.
    fn service_ref(checked: &CheckedPackage) -> &str {
        let Some(v2::service_shape::Kind::InterfaceRef(reference)) = checked.ir.services[0]
            .shapes
            .first()
            .and_then(|slot| slot.kind.as_ref())
        else {
            panic!("expected a named service shape");
        };
        reference
    }

    const CRUISE_CONTROL: &str = "package veh.common\ntype Flag: boolean\ninterface CruiseControl {\n  signal engaged : Flag @10ms\n}\n";

    #[test]
    fn catalog_and_ir_agree_when_the_import_is_in_another_file() {
        let mut db = RidlDatabase::default();
        let std = std_package(&mut db);
        let common = ridl_package(&db, "veh.common", CRUISE_CONTROL);
        // Imports bind package-wide (ADR-0002 §2): the import sits in one file
        // and the service in another, so a file-scoped scan would miss it.
        let adas = ridl_package_files(
            &db,
            "veh.adas",
            &[
                (
                    "a.ridl",
                    "package veh.adas\nimport veh.common.CruiseControl\n",
                ),
                (
                    "b.ridl",
                    "package veh.adas\nservice Cruise : CruiseControl\n",
                ),
            ],
        );
        let ws = Workspace::new(&db, vec![common, adas], BTreeMap::new());

        let checked = check_package(&db, ws, adas, std);
        let checked = without_missing_docs(checked);
        let catalog = service_catalog(&db, ws, std);

        assert!(
            checked.diagnostics.is_empty(),
            "got: {:?}",
            checked.diagnostics
        );
        assert_eq!(service_ref(&checked), "veh.common.CruiseControl");
        assert_eq!(
            catalog.entries["veh.adas.Cruise"].interface_refs,
            [service_ref(&checked)],
            "the catalog and the IR must agree on the canonical reference",
        );
    }

    #[test]
    fn catalog_and_ir_agree_when_a_local_shadows_an_import() {
        let mut db = RidlDatabase::default();
        let std = std_package(&mut db);
        let common = ridl_package(&db, "veh.common", CRUISE_CONTROL);
        // A local declaration shadows the import of the same name, so the
        // reference resolves same-package and canonicalizes bare.
        let adas = ridl_package(
            &db,
            "veh.adas",
            "package veh.adas\nimport veh.common.CruiseControl\ntype Flag: boolean\ninterface CruiseControl {\n  signal engaged : Flag @10ms\n}\nservice Cruise : CruiseControl\n",
        );
        let ws = Workspace::new(&db, vec![common, adas], BTreeMap::new());

        let checked = check_package(&db, ws, adas, std);
        let checked = without_missing_docs(checked);
        let catalog = service_catalog(&db, ws, std);

        assert!(
            checked.diagnostics.is_empty(),
            "got: {:?}",
            checked.diagnostics
        );
        assert_eq!(service_ref(&checked), "CruiseControl");
        assert_eq!(
            catalog.entries["veh.adas.Cruise"].interface_refs,
            [service_ref(&checked)],
            "the catalog and the IR must agree on the canonical reference",
        );
    }

    #[test]
    fn a_camel_case_service_lowers_under_its_global_name() {
        let checked = check_ridl(
            "veh.body",
            "package veh.body\ninterface DoorControl {}\nservice Doors : DoorControl\n",
        );
        assert!(errors(&checked).is_empty(), "{:?}", checked.diagnostics);
        assert_eq!(checked.ir.services[0].name, "veh.body.Doors");
    }

    #[test]
    fn a_dotted_service_name_is_ridl_142_with_a_suggested_name() {
        let checked = check_ridl(
            "veh.body",
            "package veh.body\ninterface DoorControl {}\nservice veh.body.doors.front : DoorControl\n",
        );
        let diagnostic = checked
            .diagnostics
            .iter()
            .find(|diagnostic| diagnostic.code == DiagCode::RIDL_142)
            .expect("RIDL-142");
        assert!(
            diagnostic.message.contains("service DoorsFront"),
            "{}",
            diagnostic.message
        );
        assert_eq!(diagnostic.fixits[0].replacement, "DoorsFront");
        assert!(checked.ir.services.is_empty(), "the old form binds nothing");
    }

    #[test]
    fn a_lowercase_one_segment_service_name_is_ridl_142() {
        let checked = check_ridl(
            "app",
            "package app\ninterface I {}\nservice doors : I\nservice cabin_2 : I\n",
        );
        let suggested: Vec<&str> = checked
            .diagnostics
            .iter()
            .filter(|diagnostic| diagnostic.code == DiagCode::RIDL_142)
            .map(|diagnostic| diagnostic.fixits[0].replacement.as_str())
            .collect();
        assert_eq!(suggested, ["Doors", "Cabin2"]);
        assert!(checked.ir.services.is_empty());
    }

    #[test]
    fn the_suggestion_drops_only_the_shared_package_prefix() {
        for (package, written, suggested) in [
            ("veh.cluster", "veh.hvac.cabin", "HvacCabin"),
            ("veh.cabin", "veh.cabin.control", "Control"),
            ("fleet.vehicle", "fleet.vehicle.doors.front", "DoorsFront"),
            ("p", "doors", "Doors"),
            ("p", "cabin_2", "Cabin2"),
            ("a.b", "a.b", "B"),
        ] {
            assert_eq!(
                suggested_service_name(package, written, &|_| false),
                suggested
            );
        }
    }

    /// A result that does not start with an upper-case letter is prefixed
    /// with `Service`, so the rule always gives a `CamelCase` name.
    #[test]
    fn the_suggestion_prefixes_service_when_it_does_not_start_upper_case() {
        assert_eq!(suggested_service_name("p", "2d", &|_| false), "Service2d");
        assert_eq!(suggested_service_name("p", "_", &|_| false), "Service");
    }

    /// An existing `CamelCase` service of the package is a declaration of the
    /// package, so a suggestion equal to its name is taken.
    #[test]
    fn the_suggestion_avoids_an_existing_camel_case_service() {
        let checked = check_ridl(
            "veh.cabin",
            "package veh.cabin\ninterface I {}\nservice Control : I\nservice control : I\n",
        );
        let diagnostic = checked
            .diagnostics
            .iter()
            .find(|diagnostic| diagnostic.code == DiagCode::RIDL_142)
            .expect("RIDL-142");
        assert_eq!(diagnostic.fixits[0].replacement, "ControlService");
    }

    /// The suggestions follow the package's file order: the old-form service
    /// of the first file is given `Control`, the one of the second file
    /// `ControlService`.
    #[test]
    fn the_suggestions_follow_the_file_order() {
        let mut db = RidlDatabase::default();
        let std = std_package(&mut db);
        let pkg = ridl_package_files(
            &db,
            "veh.cabin",
            &[
                (
                    "a.ridl",
                    "package veh.cabin\ninterface I {}\nservice control : I\n",
                ),
                (
                    "b.ridl",
                    "package veh.cabin\nservice veh.cabin.control : I\n",
                ),
            ],
        );
        let ws = Workspace::new(&db, vec![pkg], BTreeMap::new());
        let checked = check_package(&db, ws, pkg, std);
        let suggested: Vec<(&str, &str)> = checked
            .diagnostics
            .iter()
            .filter(|diagnostic| diagnostic.code == DiagCode::RIDL_142)
            .map(|diagnostic| {
                let written = if diagnostic.message.starts_with("`control`") {
                    "control"
                } else {
                    "veh.cabin.control"
                };
                (written, diagnostic.fixits[0].replacement.as_str())
            })
            .collect();
        assert!(suggested.contains(&("control", "Control")), "{suggested:?}");
        assert!(
            suggested.contains(&("veh.cabin.control", "ControlService")),
            "{suggested:?}"
        );
    }

    /// Two files of one package each declare `service S` at the same offset.
    /// The resolver binds the first; the second is TYPL-009 and is not
    /// checked, although its name range equals the winner's: its unknown
    /// shape draws no RIDL-141.
    #[test]
    fn a_duplicate_service_in_another_file_at_the_same_offset_is_not_checked() {
        let mut db = RidlDatabase::default();
        let std = std_package(&mut db);
        let pkg = ridl_package_files(
            &db,
            "app",
            &[
                ("a.ridl", "package app\nservice S : I\ninterface I {}\n"),
                ("b.ridl", "package app\nservice S : Missing\n"),
            ],
        );
        let ws = Workspace::new(&db, vec![pkg], BTreeMap::new());
        let checked = check_package(&db, ws, pkg, std);
        assert!(
            !codes(&checked).contains(&"RIDL-141"),
            "{:?}",
            checked.diagnostics
        );
        assert_eq!(checked.ir.services.len(), 1);
    }

    #[test]
    fn the_suggestion_appends_service_on_a_clash() {
        let checked = check_ridl(
            "alpha",
            "package alpha\ninterface Face {}\nservice alpha.face : Face\n",
        );
        let diagnostic = checked
            .diagnostics
            .iter()
            .find(|diagnostic| diagnostic.code == DiagCode::RIDL_142)
            .expect("RIDL-142");
        assert_eq!(diagnostic.fixits[0].replacement, "FaceService");
    }

    /// ADR-0034 decision 5: old-form declarations bind nothing, so the
    /// suggestion must also avoid the names already suggested in the same
    /// package.
    #[test]
    fn colliding_old_form_services_get_distinct_suggestions() {
        let checked = check_ridl(
            "veh.cabin",
            "package veh.cabin\ninterface I {}\n\
             service veh.cabin.control : I\nservice control : I\nservice veh.cabin.control_ : I\n",
        );
        let suggested: Vec<&str> = checked
            .diagnostics
            .iter()
            .filter(|diagnostic| diagnostic.code == DiagCode::RIDL_142)
            .map(|diagnostic| diagnostic.fixits[0].replacement.as_str())
            .collect();
        assert_eq!(suggested, ["Control", "ControlService", "ControlService2"]);
    }

    /// The suggestion avoids the rsdl declarations of the package too, which
    /// the resolver does not bind.
    #[test]
    fn the_suggestion_avoids_an_rsdl_declaration_of_the_package() {
        let mut db = RidlDatabase::default();
        let std = std_package(&mut db);
        let pkg = ridl_package_files(
            &db,
            "veh.cabin",
            &[
                (
                    "a.ridl",
                    "package veh.cabin\ninterface I {}\nservice control : I\n",
                ),
                ("b.rsdl", "package veh.cabin\ncomponent Control {}\n"),
            ],
        );
        let ws = Workspace::new(&db, vec![pkg], BTreeMap::new());
        let checked = check_package(&db, ws, pkg, std);
        let diagnostic = checked
            .diagnostics
            .iter()
            .find(|diagnostic| diagnostic.code == DiagCode::RIDL_142)
            .expect("RIDL-142");
        assert_eq!(diagnostic.fixits[0].replacement, "ControlService");
    }

    /// The RIDL-142 fix-it of the first `ridl.toml` migration case:
    /// `import veh.common.Cabin` binds `Cabin` in `veh.hvac`, so the suggestion
    /// for `veh.hvac.cabin` is not `Cabin` (ADR-0034 decision 5 step 3).
    fn suggestion_beside_an_import(import: &str) -> String {
        let mut db = RidlDatabase::default();
        let std = std_package(&mut db);
        let common = ridl_package(
            &db,
            "veh.common",
            "package veh.common\ntype Level: integer [0..10]\n\
             interface Cabin { signal level: Level @[100ms..1s] }\n\
             interface Zone { signal zone: Level @[100ms..1s] }\n",
        );
        let hvac = ridl_package(
            &db,
            "veh.hvac",
            &format!("package veh.hvac\n{import}\nservice veh.hvac.cabin : Zone\n"),
        );
        let ws = Workspace::new(&db, vec![common, hvac], BTreeMap::new());
        let checked = check_package(&db, ws, hvac, std);
        checked
            .diagnostics
            .iter()
            .find(|diagnostic| diagnostic.code == DiagCode::RIDL_142)
            .expect("RIDL-142")
            .fixits[0]
            .replacement
            .clone()
    }

    #[test]
    fn the_suggestion_avoids_an_imported_name() {
        assert_eq!(
            suggestion_beside_an_import("import veh.common.Cabin\nimport veh.common.Zone"),
            "CabinService"
        );
    }

    #[test]
    fn the_suggestion_avoids_an_import_alias() {
        assert_eq!(
            suggestion_beside_an_import("import veh.common.Zone\nimport veh.common.Level as Cabin"),
            "CabinService"
        );
    }

    /// `ridl.std` declares `Message`, which every package sees without an
    /// import, so the suggestion for an inline `message` is not `Message`.
    #[test]
    fn the_suggestion_avoids_a_std_name() {
        let checked = check_ridl(
            "veh.diag",
            "package veh.diag\nservice message {\n  signal latest: Message @[100ms..1s]\n}\n",
        );
        let diagnostic = checked
            .diagnostics
            .iter()
            .find(|diagnostic| diagnostic.code == DiagCode::RIDL_142)
            .expect("RIDL-142");
        assert_eq!(diagnostic.fixits[0].replacement, "MessageService");
    }

    #[test]
    fn a_service_and_an_interface_of_one_name_are_typl_009() {
        assert_eq!(
            resolver_codes(
                "veh.hvac",
                "package veh.hvac\ntype State: integer [0..1]\n\
                 interface Cabin { signal i : State @[100ms..1s] }\n\
                 service Cabin { signal s : State @[100ms..1s] }\n",
            ),
            ["TYPL-009"]
        );
    }

    #[test]
    fn a_service_in_a_type_position_is_not_a_type() {
        let checked = check_ridl(
            "p",
            "package p\ninterface I {}\nservice S : I\nstruct X { s: S }\n",
        );
        assert!(
            checked
                .diagnostics
                .iter()
                .any(|diagnostic| diagnostic.message.contains("names a service")),
            "{:?}",
            checked.diagnostics
        );
    }

    #[test]
    fn a_doc_link_names_a_service_and_its_member() {
        let checked = check_ridl(
            "p",
            "package p\ntype V: integer [0..1]\n\
             interface I { signal level: V @[100ms..1s] }\n\
             /// Published as [S]; see [S.level].\nservice S : I\n",
        );
        assert!(
            !codes(&checked).contains(&"TYPL-401"),
            "{:?}",
            checked.diagnostics
        );
    }

    #[test]
    fn a_same_package_duplicate_service_is_typl_009_and_lowers_once() {
        let source = format!(
            "{PRELUDE}interface I {{\n  signal a : Speed @10ms\n}}\nservice Cruise : I\nservice Cruise : I\n"
        );
        assert_eq!(resolver_codes("app", &source), ["TYPL-009"]);
        let checked = check_ridl("app", &source);
        assert_eq!(checked.ir.services.len(), 1);
        assert_eq!(checked.ir.services[0].name, "app.Cruise");
    }

    // --- the interface identity fold (lock design §3, §4, §8) --------------

    /// Two interfaces and one inline shape. The file order — `Zone`, `Cabin`,
    /// then the service — is not the byte order of the names, so the fold's
    /// order shows in the numbers it assigns.
    const NUMBERED: &str = "package veh.hvac
type State: integer [0..1]
interface Zone { signal z : State @[100ms..1s] }
interface Cabin { signal c : State @[100ms..1s] }
service Rear { signal r : State @[100ms..1s] }
";

    /// A workspace-member package whose files are all `.ridl` and which
    /// carries `lock_text` as its `interfaces.lock` (the loader's
    /// [`PackageLock`], with the path the loader would record: the package
    /// directory joined with the file name).
    fn ridl_package_with_lock(
        db: &RidlDatabase,
        name: &str,
        files: &[(&str, &str)],
        lock_text: &str,
    ) -> Package {
        let dir = name.replace('.', "/");
        let inputs = files
            .iter()
            .map(|(file_name, text)| {
                InputFile::new(db, format!("{dir}/{file_name}"), text.to_string())
            })
            .collect();
        let lock = ridl_core::interface_lock::parse(lock_text).expect("the fixture lock parses");
        Package::new(
            db,
            name.to_string(),
            name.to_string(),
            inputs,
            PackageOrigin::WorkspaceMember,
            BTreeMap::new(),
            TimingDefaults::default(),
            Some(PackageLock {
                path: format!("{dir}/interfaces.lock"),
                text: lock_text.to_string(),
                lock,
            }),
        )
    }

    /// Checks a single-package workspace whose `.ridl` files ride with a lock.
    fn check_ridl_with_lock(name: &str, files: &[(&str, &str)], lock_text: &str) -> CheckedPackage {
        let mut db = RidlDatabase::default();
        let std = std_package(&mut db);
        let pkg = ridl_package_with_lock(&db, name, files, lock_text);
        let ws = Workspace::new(&db, vec![pkg], BTreeMap::new());
        check_package(&db, ws, pkg, std)
    }

    /// `(key, number, provisional)` for every shape of the package, in IR
    /// order — an inline shape keyed `service:<name>` as the lock spells it.
    fn numbering(checked: &CheckedPackage) -> Vec<(String, u32, bool)> {
        checked
            .ir
            .shapes()
            .map(|shape| {
                let key = if shape.is_inline() {
                    format!("service:{}", shape.name)
                } else {
                    shape.name.to_string()
                };
                (key, shape.interface.number, shape.interface.provisional)
            })
            .collect()
    }

    /// The [`FileId`] the checker stamps on a lock diagnostic: the index after
    /// the package's `files` (plan decision PD-12), built the way any renderer
    /// builds it — by interning that many files, then the lock.
    fn lock_file_id(files: usize) -> FileId {
        let mut sources = SourceMap::new();
        for index in 0..files {
            sources.file_id(&format!("file-{index}"), "");
        }
        sources.file_id("interfaces.lock", "")
    }

    /// The byte range of `line` inside `text`, which must hold it once.
    fn line_range(text: &str, line: &str) -> TextRange {
        let start = text.find(line).expect("the line is in the text");
        TextRange::new(
            TextSize::from(start as u32),
            TextSize::from((start + line.len()) as u32),
        )
    }

    #[test]
    fn frozen_numbers_come_from_the_lock() {
        let checked = check_ridl_with_lock(
            "veh.hvac",
            &[("hvac.ridl", NUMBERED)],
            "next 9\nCabin 7\nservice:veh.hvac.Rear 2\nZone 4\n",
        );
        assert!(codes(&checked).is_empty(), "got: {:?}", checked.diagnostics);
        assert_eq!(
            numbering(&checked),
            [
                ("Zone".to_string(), 4, false),
                ("Cabin".to_string(), 7, false),
                ("service:veh.hvac.Rear".to_string(), 2, false),
            ]
        );
    }

    /// Design §3: a declaration with no entry takes the numbers from `next`
    /// upward in byte order of the name (`Cabin` < `Zone` < `veh.hvac.Rear`),
    /// whatever the file order; with no lock at all, from 1.
    #[test]
    fn provisional_numbers_follow_byte_order_from_next() {
        let checked =
            check_ridl_with_lock("veh.hvac", &[("hvac.ridl", NUMBERED)], "next 3\nZone 1\n");
        assert!(codes(&checked).is_empty(), "got: {:?}", checked.diagnostics);
        assert_eq!(
            numbering(&checked),
            [
                ("Zone".to_string(), 1, false),
                ("Cabin".to_string(), 3, true),
                ("service:veh.hvac.Rear".to_string(), 4, true),
            ]
        );

        let checked = check_ridl("veh.hvac", NUMBERED);
        assert!(codes(&checked).is_empty(), "got: {:?}", checked.diagnostics);
        assert_eq!(
            numbering(&checked),
            [
                ("Zone".to_string(), 2, true),
                ("Cabin".to_string(), 1, true),
                ("service:veh.hvac.Rear".to_string(), 3, true),
            ],
            "with no lock every number is provisional, from 1"
        );
    }

    /// Design §3, §12 bullet 1: a file rename or move changes no number,
    /// because the order is the names', not the files'.
    #[test]
    fn a_file_rename_leaves_every_number_unchanged() {
        const ZONE: &str = "package veh.hvac\ntype State: integer [0..1]\ninterface Zone { signal z : State @[100ms..1s] }\n";
        const CABIN: &str = "package veh.hvac\ninterface Cabin { signal c : State @[100ms..1s] }\nservice Rear { signal r : State @[100ms..1s] }\n";
        let mut db = RidlDatabase::default();
        let std = std_package(&mut db);
        let before = ridl_package_files(&db, "veh.hvac", &[("a.ridl", ZONE), ("b.ridl", CABIN)]);
        let after = ridl_package_files(&db, "veh.hvac", &[("a.ridl", CABIN), ("b.ridl", ZONE)]);
        let ws = Workspace::new(&db, vec![before, after], BTreeMap::new());

        let mut before = numbering(&check_package(&db, ws, before, std));
        let mut after = numbering(&check_package(&db, ws, after, std));
        before.sort();
        after.sort();
        assert_eq!(before, after);
        assert_eq!(
            before,
            [
                ("Cabin".to_string(), 1, true),
                ("Zone".to_string(), 2, true),
                ("service:veh.hvac.Rear".to_string(), 3, true),
            ]
        );
    }

    /// A service and an interface share the package's namespace, so a service
    /// named like an interface is TYPL-009 (ADR-0034 decision 2), and only the
    /// first declaration is numbered.
    #[test]
    fn a_service_and_an_interface_of_one_name_are_one_entry() {
        const CABINS: &str = "package veh.hvac
type State: integer [0..1]
interface Cabin { signal i : State @[100ms..1s] }
service Cabin { signal s : State @[100ms..1s] }
";
        assert_eq!(resolver_codes("veh.hvac", CABINS), ["TYPL-009"]);
        let checked = check_ridl("veh.hvac", CABINS);
        assert!(errors(&checked).is_empty(), "{:?}", checked.diagnostics);
        assert_eq!(numbering(&checked), [("Cabin".to_string(), 1, true)]);
    }

    /// Design §3: the inline shape's number is written on the `Interface`
    /// inside the service's `INLINE` slot, keyed by the service's global
    /// name; the service itself has no number.
    #[test]
    fn an_inline_shape_is_numbered_under_its_service_key() {
        let checked = check_ridl_with_lock(
            "veh.hvac",
            &[("hvac.ridl", NUMBERED)],
            "next 2\nservice:veh.hvac.Rear 1\n",
        );
        assert!(codes(&checked).is_empty(), "got: {:?}", checked.diagnostics);
        let Some(v2::service_shape::Kind::Inline(inline)) =
            checked.ir.services[0].shapes[0].kind.as_ref()
        else {
            panic!("the service holds an inline shape");
        };
        assert_eq!((inline.number, inline.provisional), (1, false));
        assert_eq!(
            numbering(&checked),
            [
                ("Zone".to_string(), 3, true),
                ("Cabin".to_string(), 2, true),
                ("service:veh.hvac.Rear".to_string(), 1, false),
            ]
        );
    }

    /// Design §9: the lock's retired entries reach `Package.retired` in
    /// number order, the key spelled as the lock spells it (PD-2), and a
    /// retired entry is never an orphan.
    #[test]
    fn retired_entries_reach_the_ir() {
        let checked = check_ridl_with_lock(
            "veh.hvac",
            &[("hvac.ridl", NUMBERED)],
            "next 6\nCabin 1\nservice:veh.hvac.Gone 5 retired\nZone 3\nOld 2 retired\nservice:veh.hvac.Rear 4\n",
        );
        assert!(codes(&checked).is_empty(), "got: {:?}", checked.diagnostics);
        assert_eq!(
            checked.ir.retired,
            [
                v2::RetiredInterface {
                    name: "Old".to_string(),
                    number: 2,
                },
                v2::RetiredInterface {
                    name: "service:veh.hvac.Gone".to_string(),
                    number: 5,
                },
            ]
        );
        assert!(
            numbering(&checked)
                .iter()
                .all(|(_, _, provisional)| !provisional),
            "every declaration has its entry"
        );

        let checked = check_ridl("veh.hvac", NUMBERED);
        assert_eq!(checked.ir.retired, Vec::new(), "no lock, nothing retired");
    }

    /// Design §4: a retired entry's name is free. Declared again, it is a new
    /// interface with a provisional number, and the retired entry stays.
    #[test]
    fn a_retired_name_declared_again_is_a_new_provisional_interface() {
        let checked = check_ridl_with_lock(
            "veh.hvac",
            &[("hvac.ridl", NUMBERED)],
            "next 4\nCabin 1 retired\nZone 2\nservice:veh.hvac.Rear 3\n",
        );
        assert!(codes(&checked).is_empty(), "got: {:?}", checked.diagnostics);
        assert_eq!(
            numbering(&checked),
            [
                ("Zone".to_string(), 2, false),
                ("Cabin".to_string(), 4, true),
                ("service:veh.hvac.Rear".to_string(), 3, false),
            ]
        );
        assert_eq!(
            checked.ir.retired,
            [v2::RetiredInterface {
                name: "Cabin".to_string(),
                number: 1,
            }]
        );
    }

    /// Design §4, §8: a live entry with no declaration is RIDL-409 on the
    /// entry's own line of the lock file (PD-3, PD-12). With no declaration
    /// without an entry, the message names `--retire` alone, with the
    /// package directory as `ridl lock` takes it (PD-4).
    #[test]
    fn an_orphan_entry_names_retire_alone() {
        let lock = "next 5\nCabin 1\nLegacy 2\nZone 3\nservice:veh.hvac.Rear 4\n";
        let checked = check_ridl_with_lock("veh.hvac", &[("hvac.ridl", NUMBERED)], lock);
        let checked = without_missing_docs(checked);
        assert_eq!(codes(&checked), ["RIDL-409"]);
        let diagnostic = &checked.diagnostics[0];
        assert_eq!(diagnostic.severity, Severity::Error);
        assert_eq!(
            diagnostic.message,
            "`Legacy` is a live entry of `interfaces.lock` with no declaration in the unit: run \
             `ridl lock veh/hvac --retire Legacy` to record that the interface is gone"
        );
        assert_eq!(
            diagnostic.primary.file,
            lock_file_id(1),
            "the lock is index `files.len()`"
        );
        assert_eq!(diagnostic.primary.range, line_range(lock, "Legacy 2"));
        assert!(
            diagnostic.labels.is_empty(),
            "the rename hint is `ridl check`'s alone"
        );
        assert!(
            numbering(&checked)
                .iter()
                .all(|(_, _, provisional)| !provisional),
            "the declared shapes keep their frozen numbers"
        );
    }

    /// Design §4, §8: with a declaration without an entry beside the orphan,
    /// the message names both commands — the compiler reads no baseline, so
    /// it cannot tell a rename from a new interface. One RIDL-409 per orphan,
    /// in file order; a `service:` key is named as the lock spells it.
    #[test]
    fn an_orphan_entry_beside_an_unentered_declaration_names_both_commands() {
        let lock = "next 4\nCabin 1\nLegacy 2\nservice:veh.hvac.Old 3\n";
        let checked = check_ridl_with_lock("veh.hvac", &[("hvac.ridl", NUMBERED)], lock);
        let checked = without_missing_docs(checked);
        assert_eq!(codes(&checked), ["RIDL-409", "RIDL-409"]);
        assert_eq!(
            messages(&checked),
            [
                "`Legacy` is a live entry of `interfaces.lock` with no declaration in the unit: \
                 run `ridl lock veh/hvac --rename Legacy=New` when a declaration without an entry, \
                 `New`, is this interface under a new name, or `ridl lock veh/hvac --retire Legacy` \
                 when the interface is gone",
                "`service:veh.hvac.Old` is a live entry of `interfaces.lock` with no declaration in \
                 the unit: run `ridl lock veh/hvac --rename service:veh.hvac.Old=New` when a \
                 declaration without an entry, `New`, is this interface under a new name, or \
                 `ridl lock veh/hvac --retire service:veh.hvac.Old` when the interface is gone",
            ]
        );
        assert_eq!(
            checked.diagnostics[1].primary.range,
            line_range(lock, "service:veh.hvac.Old 3")
        );
        assert_eq!(
            numbering(&checked),
            [
                ("Zone".to_string(), 4, true),
                ("Cabin".to_string(), 1, false),
                ("service:veh.hvac.Rear".to_string(), 5, true),
            ],
            "the orphans' numbers are never reused: provisional numbers start at `next`"
        );
    }

    // --- numbering runs once per unit ---------------------------------------

    /// One unit of several source packages, as the loader builds it: every
    /// package carries the unit name and the unit's one `interfaces.lock`
    /// (the loader's [`PackageLock`], with the path it records: the manifest
    /// directory joined with the file name). Each package is one `.ridl`
    /// file at the path its dotted name gives.
    struct UnitFixture {
        db: RidlDatabase,
        std: Package,
        ws: Workspace,
        unit: String,
    }

    impl UnitFixture {
        fn new(unit: &str, lock_text: Option<&str>, packages: &[(&str, &str)]) -> Self {
            let mut db = RidlDatabase::default();
            let std = std_package(&mut db);
            let lock = lock_text.map(|text| PackageLock {
                path: format!("{}/interfaces.lock", unit.replace('.', "/")),
                text: text.to_string(),
                lock: ridl_core::interface_lock::parse(text).expect("the fixture lock parses"),
            });
            let packages = packages
                .iter()
                .map(|(name, text)| {
                    let file = InputFile::new(
                        &db,
                        format!("{}.ridl", name.replace('.', "/")),
                        text.to_string(),
                    );
                    Package::new(
                        &db,
                        name.to_string(),
                        unit.to_string(),
                        vec![file],
                        PackageOrigin::WorkspaceMember,
                        BTreeMap::new(),
                        TimingDefaults::default(),
                        lock.clone(),
                    )
                })
                .collect();
            let ws = Workspace::new(&db, packages, BTreeMap::new());
            Self {
                db,
                std,
                ws,
                unit: unit.to_string(),
            }
        }

        /// The two-package unit `u`: `u` holds `interface Session {}` and
        /// `u.cluster` holds `interface Speed {}`.
        fn session_and_speed(lock_text: Option<&str>) -> Self {
            Self::new(
                "u",
                lock_text,
                &[
                    ("u", "package u\ninterface Session {}\n"),
                    ("u.cluster", "package u.cluster\ninterface Speed {}\n"),
                ],
            )
        }

        /// The package named `name`, checked, without TYPL-406.
        fn check(&self, name: &str) -> CheckedPackage {
            let pkg = package_of(&self.db, self.ws, name.to_string())
                .expect("the package is in the fixture");
            without_missing_docs(check_package(&self.db, self.ws, pkg, self.std))
        }

        /// `(lock key, number, provisional)` for every shape of the package
        /// named `name`, in IR order: the catalog name for a declared
        /// interface, `service:<name>` for an inline shape.
        fn numbers(&self, name: &str) -> Vec<(String, u32, bool)> {
            let checked = self.check(name);
            assert!(codes(&checked).is_empty(), "got: {:?}", checked.diagnostics);
            checked
                .ir
                .shapes()
                .map(|shape| {
                    let key = if shape.is_inline() {
                        format!("service:{}", shape.name)
                    } else {
                        checked.ir.catalog_name(&shape)
                    };
                    (key, shape.interface.number, shape.interface.provisional)
                })
                .collect()
        }

        fn numbering(&self) -> &UnitNumbering {
            unit_numbering(&self.db, self.ws, self.unit.clone(), self.std)
        }
    }

    fn retired(name: &str, number: u32) -> v2::RetiredInterface {
        v2::RetiredInterface {
            name: name.to_string(),
            number,
        }
    }

    /// Catalog design, `interfaces.lock`: with no lock, the provisional
    /// numbers run over the whole unit in byte order of the name —
    /// `Session` before `cluster.Speed` — not per package from 1.
    #[test]
    fn provisional_numbers_run_over_the_unit_in_name_byte_order() {
        let unit = UnitFixture::session_and_speed(None);
        assert_eq!(unit.numbers("u"), [("Session".to_string(), 1, true)]);
        assert_eq!(
            unit.numbers("u.cluster"),
            [("cluster.Speed".to_string(), 2, true)]
        );
    }

    /// The order is the byte order of the name, not the whole lock key: the
    /// `service:` prefix of an inline shape is not part of the order. The
    /// root's inline service `Alpha` (key `service:u.Alpha`) sorts after
    /// `cluster.Speed` by name, and before it by whole key.
    #[test]
    fn provisional_numbers_follow_name_byte_order_not_whole_key_order() {
        let unit = UnitFixture::new(
            "u",
            None,
            &[
                (
                    "u",
                    "package u\ntype Level: integer [0..1]\nservice Alpha { signal z : Level @[100ms..1s] }\n",
                ),
                ("u.cluster", "package u.cluster\ninterface Speed {}\n"),
            ],
        );
        assert_eq!(
            unit.numbers("u.cluster"),
            [("cluster.Speed".to_string(), 1, true)]
        );
        assert_eq!(
            unit.numbers("u"),
            [("service:u.Alpha".to_string(), 2, true)]
        );
    }

    /// The order is the byte order of the name, not the package order: the
    /// root's inline service `Zone` sorts after `cluster.Speed` by name,
    /// although its package `u` sorts before `u.cluster`.
    #[test]
    fn provisional_numbers_follow_name_byte_order_not_package_order() {
        let unit = UnitFixture::new(
            "u",
            None,
            &[
                (
                    "u",
                    "package u\ntype Level: integer [0..1]\nservice Zone { signal z : Level @[100ms..1s] }\n",
                ),
                ("u.cluster", "package u.cluster\ninterface Speed {}\n"),
            ],
        );
        assert_eq!(
            unit.numbers("u.cluster"),
            [("cluster.Speed".to_string(), 1, true)]
        );
        assert_eq!(unit.numbers("u"), [("service:u.Zone".to_string(), 2, true)]);
    }

    /// A subpackage's shape is frozen by the entry under its relative key,
    /// not under its short name.
    #[test]
    fn a_live_entry_freezes_a_subpackage_shape_under_its_relative_key() {
        let unit = UnitFixture::session_and_speed(Some("next 3\ncluster.Speed 1\nSession 2\n"));
        assert_eq!(
            unit.numbers("u.cluster"),
            [("cluster.Speed".to_string(), 1, false)]
        );
        assert_eq!(unit.numbers("u"), [("Session".to_string(), 2, false)]);
    }

    /// A retired entry reaches `Package.retired` of the source package its
    /// relative name names, spelled as its lock key.
    #[test]
    fn a_retired_entry_lands_on_the_package_its_relative_name_names() {
        let unit = UnitFixture::session_and_speed(Some(
            "next 4\ncluster.Speed 1\nSession 2\ncluster.Old 3 retired\n",
        ));
        assert_eq!(
            unit.check("u.cluster").ir.retired,
            [retired("cluster.Old", 3)]
        );
        assert!(unit.check("u").ir.retired.is_empty());
    }

    /// A unit whose root package is empty has no package named like the
    /// unit, so the anchor is the first package in byte order. A retired
    /// entry of the root (`Old`) is carried by that anchor as the lock
    /// spells it, which is also the entry's catalog name.
    #[test]
    fn a_root_owned_retired_entry_lands_on_a_non_root_anchor_as_spelled() {
        let unit = UnitFixture::new(
            "u",
            Some("next 4\na.Foo 1\nb.Foo 2\nOld 3 retired\n"),
            &[
                ("u.a", "package u.a\ninterface Foo {}\n"),
                ("u.b", "package u.b\ninterface Foo {}\n"),
            ],
        );
        let anchor = unit.check("u.a");
        assert!(codes(&anchor).is_empty(), "got: {:?}", anchor.diagnostics);
        assert_eq!(anchor.ir.retired, [retired("Old", 3)]);
        assert!(unit.check("u.b").ir.retired.is_empty());
    }

    /// A retired entry whose package is not in the unit, and a retired
    /// `service:` entry, reach the anchor package's `retired` as the lock
    /// spells them; no other package carries them.
    #[test]
    fn a_retired_entry_of_a_missing_package_and_a_service_land_on_the_anchor() {
        let unit = UnitFixture::session_and_speed(Some(
            "next 5\ncluster.Speed 1\nSession 2\ngone.Old 3 retired\nservice:veh.x 4 retired\n",
        ));
        let anchor = unit.check("u");
        assert!(codes(&anchor).is_empty(), "got: {:?}", anchor.diagnostics);
        assert_eq!(
            anchor.ir.retired,
            [retired("gone.Old", 3), retired("service:veh.x", 4)]
        );
        assert!(unit.check("u.cluster").ir.retired.is_empty());
    }

    /// A live entry with no declaration anywhere in the unit is one RIDL-409,
    /// reported by the anchor package on the entry's line of the unit's lock,
    /// and the message names `ridl lock <unit dir>`.
    #[test]
    fn an_orphan_is_ridl_409_once_from_the_anchor_package() {
        let lock = "next 3\ncluster.Gone 1\n";
        let unit = UnitFixture::session_and_speed(Some(lock));
        let anchor = unit.check("u");
        assert_eq!(codes(&anchor), ["RIDL-409"]);
        assert!(codes(&unit.check("u.cluster")).is_empty());
        let diagnostic = &anchor.diagnostics[0];
        assert_eq!(
            diagnostic.message,
            "`cluster.Gone` is a live entry of `interfaces.lock` with no declaration in the unit: \
             run `ridl lock u --rename cluster.Gone=New` when a declaration without an entry, \
             `New`, is this interface under a new name, or `ridl lock u --retire cluster.Gone` \
             when the interface is gone"
        );
        assert_eq!(
            diagnostic.primary.file,
            lock_file_id(1),
            "the lock is index `files.len()` of the anchor package"
        );
        assert_eq!(diagnostic.primary.range, line_range(lock, "cluster.Gone 1"));
    }

    /// A lock key is relative to the unit, so one spelled with the unit
    /// prefix names no declaration: RIDL-409 from the anchor, and the shape
    /// it meant stays provisional.
    #[test]
    fn a_key_spelled_with_the_unit_prefix_names_nothing() {
        let unit = UnitFixture::new(
            "u",
            Some("next 2\nu.cluster.Speed 1\n"),
            &[
                ("u", "package u\n"),
                ("u.cluster", "package u.cluster\ninterface Speed {}\n"),
            ],
        );
        assert_eq!(codes(&unit.check("u")), ["RIDL-409"]);
        assert_eq!(
            unit.numbers("u.cluster"),
            [("cluster.Speed".to_string(), 2, true)]
        );
    }

    /// Two source packages of one unit may declare the same short name: the
    /// relative keys differ, so each gets its own number. With no root
    /// package, the anchor is the first package of the unit in byte order.
    #[test]
    fn the_same_short_name_in_two_packages_gets_two_numbers() {
        let unit = UnitFixture::new(
            "u",
            None,
            &[
                ("u.b", "package u.b\ninterface Foo {}\n"),
                ("u.a", "package u.a\ninterface Foo {}\n"),
            ],
        );
        assert_eq!(unit.numbers("u.a"), [("a.Foo".to_string(), 1, true)]);
        assert_eq!(unit.numbers("u.b"), [("b.Foo".to_string(), 2, true)]);
        assert_eq!(unit.numbering().anchor, "u.a");
    }

    /// Decision 3: a unit whose manifest directory holds no source is still
    /// numbered from the lock beside its manifest.
    #[test]
    fn an_empty_root_still_numbers_its_subpackages() {
        let unit = UnitFixture::new(
            "u",
            Some("next 2\na.Foo 1\n"),
            &[("u.a", "package u.a\ninterface Foo {}\n")],
        );
        assert_eq!(unit.numbers("u.a"), [("a.Foo".to_string(), 1, false)]);
    }

    #[test]
    #[allow(deprecated)]
    fn match_clauses_lower_literal_and_constant_with_compatible_search_text() {
        for (prefix, clause, constant) in [
            ("", "/[A-Z]{17}/", None),
            ("const VIN = /[A-Z]{17}/\n", "VIN", Some("VIN")),
        ] {
            let checked = check_source(
                "test",
                &format!("package test\n{prefix}type Vin : string [17 matches {clause}]\n"),
            );
            let def = checked
                .ir
                .decls
                .iter()
                .find_map(|d| match &d.kind {
                    Some(v2::decl::Kind::TypeDef(def)) => Some(def),
                    _ => None,
                })
                .unwrap();
            let constraint = def.constraint.as_ref().unwrap();
            assert_eq!(constraint.pattern.as_deref(), Some("/^(?:[A-Z]{17})$/"));
            assert_eq!(constraint.pattern_const.as_deref(), constant);
            assert_eq!(
                constraint.matches,
                vec![v2::Match {
                    pattern: Some("/[A-Z]{17}/".into()),
                    pattern_const: constant.map(str::to_owned)
                }]
            );
        }
    }
}
