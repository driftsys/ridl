//! Rename.
//!
//! Rename produces a workspace-wide edit that rewrites a type-level declaration
//! (`type`, `const`, `struct`, `enum`, `enumset`, `union`) and every reference
//! to it. Member names — fields, enum values, union arms — are **out of
//! scope**: the resolver exposes only top-level symbols, so [`nav::symbol_at`]
//! does not resolve a member, and a member rename would need its own resolution
//! pass.
//!
//! The edit is assembled from four sources, because no single walk covers them
//! all:
//!
//! 1. the declaration site itself;
//! 2. every resolved reference, via [`nav::find_references`] — a qualified
//!    reference (`pkg.Name`) spans the whole path, so each reference is narrowed
//!    to its final segment with [`nav::final_segment_range`];
//! 3. a **separate import-statement pass**: [`nav::find_references`] includes
//!    import lines for services, but skips them for other symbols. This pass
//!    walks every importing package's `import` declarations, checks for binding
//!    collisions and rewrites the imported-name segment — never the alias
//!    (`import pkg.OldName as Alias` keeps `Alias`). Duplicate edits from the
//!    service reference walk are removed when the edits are assembled;
//! 4. every doc link and `@see` target that resolves to the symbol, via
//!    [`nav::doc_link_references`] (ADR-0026) — the segment that names the
//!    symbol, so `[veh.common.Gear.PARK]` keeps its path and its member.
//!
//! A rename can also be invoked *from* an import line, where [`nav::symbol_at`]
//! finds nothing; [`nav::import_at`] is the fallback entry point for that. From
//! a doc link, [`nav::resolve_doc_link_at`] is the entry point: the cursor must
//! sit on the segment that names the declaration, and that declaration is what
//! is renamed.
//!
//! Three rejections, each surfaced to the client as an error (or a null
//! `prepareRename`): the new name is a reserved word, it violates the case
//! convention (general form §3 R7 — a type stays CamelCase, a constant stays
//! SCREAMING_SNAKE), or it collides with an existing binding in a package the
//! rename would touch or a local name at an edited contract reference. A package
//! binding is a declaration or an import, under its alias or its last segment.
//! The import the rename rewrites is excluded from this check.

use ridl_core::db::InputFile;
use ridl_core::package::{Package, Workspace};
use ridl_sem::{Symbol, SymbolKind, resolve_package};
use ridl_syntax::SyntaxNode;
use ridl_syntax::ast::AstNode;
use ridl_syntax::keywords;
use rowan::{TextRange, TextSize};

use crate::nav;

/// One in-place edit: replace `range` in `file` with the new name.
pub struct Edit {
    pub file: InputFile,
    pub range: TextRange,
}

/// Why a rename was rejected. Each variant renders to the message the client
/// shows.
pub enum RenameError {
    /// The cursor is not on a renameable declaration or reference.
    NotRenameable,
    /// The new name is a family reserved word.
    Reserved(String),
    /// The new name breaks the case convention for the symbol's kind.
    CaseConvention(String),
    /// The new name already names a declaration, import or local value in an
    /// affected package.
    Collision(String),
}

impl RenameError {
    /// The human-readable message for the LSP error response.
    pub fn message(&self) -> String {
        match self {
            RenameError::NotRenameable => "there is no renameable symbol here".to_string(),
            RenameError::Reserved(name) => {
                format!("`{name}` is a reserved word and cannot be a name")
            }
            RenameError::CaseConvention(message) => message.clone(),
            RenameError::Collision(name) => {
                format!(
                    "`{name}` already names a declaration, import or local value in an affected package"
                )
            }
        }
    }
}

/// The name span rename would rewrite for the cursor at `offset`, or `None` when
/// the cursor is not on a renameable symbol — the `prepareRename` answer.
pub fn prepare(
    db: &dyn salsa::Database,
    ws: Workspace,
    std: Package,
    pkg: Package,
    file: InputFile,
    offset: TextSize,
) -> Option<TextRange> {
    let (symbol, span) = locate(db, ws, std, pkg, file, offset)?;
    // A symbol declared in the embedded `ridl.std` cannot be renamed — the
    // built-in source has no editable file, so any edit would be partial (the
    // declaration is dropped while user references are rewritten). Green-lighting
    // it here would let a rename silently corrupt the user's file, so refuse.
    if is_builtin(db, std, &symbol) {
        return None;
    }
    Some(span)
}

/// The workspace edit renaming the symbol under the cursor to `new_name`, or a
/// [`RenameError`] when the rename is rejected.
///
/// `packages` is the every-package universe (workspace members, standalone
/// overlays, and `ridl.std`) references and imports are searched across.
#[allow(clippy::too_many_arguments)]
pub fn rename(
    db: &dyn salsa::Database,
    ws: Workspace,
    std: Package,
    pkg: Package,
    file: InputFile,
    offset: TextSize,
    packages: &[Package],
    new_name: &str,
) -> Result<Vec<Edit>, RenameError> {
    let (target, _) = locate(db, ws, std, pkg, file, offset).ok_or(RenameError::NotRenameable)?;
    rename_symbol(db, ws, std, packages, target, new_name)
}

/// The workspace edit renaming the declaration `target` to `new_name`, or a
/// [`RenameError`] when the rename is rejected. [`rename`] after the cursor is
/// resolved; the rsdl rename of a declared interface enters here.
pub fn rename_symbol(
    db: &dyn salsa::Database,
    ws: Workspace,
    std: Package,
    packages: &[Package],
    target: Symbol,
    new_name: &str,
) -> Result<Vec<Edit>, RenameError> {
    // Reject: a symbol declared in the embedded `ridl.std`. Its declaration
    // lives in a built-in source with no editable file, so the declaration edit
    // would be silently dropped while user references are rewritten, leaving them
    // dangling. Refuse the whole rename rather than emit a partial edit.
    if is_builtin(db, std, &target) {
        return Err(RenameError::NotRenameable);
    }

    // Renaming to the current name is a no-op, not a collision.
    if new_name == target.name {
        return Ok(Vec::new());
    }

    // Reject: a reserved word.
    if keywords::is_reserved(new_name) {
        return Err(RenameError::Reserved(new_name.to_string()));
    }
    // Reject: a case-convention violation (general form §3 R7).
    check_case(&target, new_name)?;

    // Reject: a collision in the declaring package. An import counts as well
    // as a declaration: with `import b.Velocity` in the declaring package,
    // renaming `Speed` to `Velocity` would leave every bare `Velocity` bound
    // to the new declaration instead of the import (driftsys/ridl#842).
    let declaring = package_named(db, packages, &target.package);
    if let Some(declaring) = declaring
        && (declares(db, ws, std, declaring, new_name)
            || imports_bind(db, declaring, new_name, |qualified| {
                import_binds(qualified, &target)
            }))
    {
        return Err(RenameError::Collision(new_name.to_string()));
    }

    let mut edits = vec![Edit {
        file: target.file,
        range: target.range,
    }];

    // Every resolved reference, narrowed to its final segment. A reference
    // spelled with an alias (`import pkg.Speed as Velocity` then a `Velocity`
    // usage) resolves to the target but is written with the alias, not the old
    // name; rewriting it would unbind the alias and break the file. Only
    // references spelled with the old name (bare `Speed` or qualified
    // `pkg.Speed`) are rewritten here — the import-statement pass below rewrites
    // the imported-name segment while leaving the alias intact.
    for (reference_file, range) in nav::find_references(db, ws, std, packages, &target) {
        let segment = nav::final_segment_range(db, reference_file, range);
        let text = reference_file.text(db);
        let segment_text = &text[usize::from(segment.start())..usize::from(segment.end())];
        if segment_text != target.name
            || (range == segment && explicit_alias(db, packages, reference_file, &target))
        {
            continue;
        }
        if nav::clause_name_collision(db, reference_file, segment, new_name, target.kind) {
            return Err(RenameError::Collision(new_name.to_string()));
        }
        edits.push(Edit {
            file: reference_file,
            range: segment,
        });
    }

    // Every doc link and `@see` target that resolves to the target, at the
    // segment that names it. The same alias rule applies: a link written with
    // an alias is left as written.
    for (link_file, segment) in nav::doc_link_references(db, ws, std, packages, &target) {
        let text = link_file.text(db);
        let segment_text = &text[usize::from(segment.start())..usize::from(segment.end())];
        if segment_text != target.name
            || (text
                .get(..usize::from(segment.start()))
                .is_some_and(|prefix| !prefix.ends_with('.'))
                && explicit_alias(db, packages, link_file, &target))
        {
            continue;
        }
        edits.push(Edit {
            file: link_file,
            range: segment,
        });
    }

    // The separate import-statement pass, with its own collision check: an
    // importing package that already binds the new name — by a declaration or
    // by another import — would then have the rewritten import clash with that
    // binding (driftsys/ridl#842). Only an unaliased import of the target is
    // rewritten into a new binding; `import a.Speed as Pace` keeps binding
    // `Pace` after the rename, so it cannot collide.
    for &importing in packages {
        let mut rebinds_target = false;
        for &import_file in importing.files(db) {
            let source = nav::source_file(db, import_file);
            for import in source.imports() {
                let Some(qualified) = import.qualified_name() else {
                    continue;
                };
                if !import_binds(qualified.syntax(), &target) {
                    continue;
                }
                rebinds_target |= import.alias().is_none();
                if let Some(token) = nav::last_segment_token(&qualified) {
                    edits.push(Edit {
                        file: import_file,
                        range: token.text_range(),
                    });
                }
            }
        }
        if rebinds_target
            && Some(importing) != declaring
            && (declares(db, ws, std, importing, new_name)
                || imports_bind(db, importing, new_name, |qualified| {
                    import_binds(qualified, &target)
                }))
        {
            return Err(RenameError::Collision(new_name.to_string()));
        }
    }

    Ok(dedup(edits))
}

/// Whether a bare use keeps an explicit import alias equal to the old name.
/// A local declaration takes precedence over an import of itself.
fn explicit_alias(
    db: &dyn salsa::Database,
    packages: &[Package],
    file: InputFile,
    target: &Symbol,
) -> bool {
    let Some(package) = packages
        .iter()
        .find(|package| package.files(db).contains(&file))
    else {
        return false;
    };
    package.name(db) != &target.package
        && package.files(db).iter().any(|file| {
            nav::source_file(db, *file).imports().any(|import| {
                import
                    .alias()
                    .is_some_and(|alias| alias.syntax().text().to_string() == target.name)
                    && import
                        .qualified_name()
                        .is_some_and(|qualified| import_binds(qualified.syntax(), target))
            })
        })
}

/// Drops repeated `(file, range)` edits — a declaration that is also
/// self-imported could otherwise be edited twice.
fn dedup(edits: Vec<Edit>) -> Vec<Edit> {
    let mut unique: Vec<Edit> = Vec::new();
    for edit in edits {
        if !unique
            .iter()
            .any(|kept| kept.file == edit.file && kept.range == edit.range)
        {
            unique.push(edit);
        }
    }
    unique
}

/// Resolves the cursor to a symbol and the name span rename rewrites at the
/// cursor (the `prepareRename` answer): a reference or declaration first,
/// then an import line (where [`nav::symbol_at`] finds nothing), then a doc
/// link whose declaration-naming segment the cursor sits on.
fn locate(
    db: &dyn salsa::Database,
    ws: Workspace,
    std: Package,
    pkg: Package,
    file: InputFile,
    offset: TextSize,
) -> Option<(Symbol, TextRange)> {
    if let Some(located) = nav::symbol_at(db, ws, std, pkg, file, offset)
        .or_else(|| nav::import_at(db, ws, std, pkg, file, offset))
    {
        let span = nav::final_segment_range(db, file, located.reference);
        return Some((located.symbol, span));
    }
    let link = nav::resolve_doc_link_at(db, ws, std, pkg, file, offset)?;
    let span = nav::symbol_segment(&link.candidate, &link.target, file.text(db))?;
    span.contains_inclusive(offset)
        .then_some((link.target.symbol, span))
}

/// Rejects a new name that breaks the case convention for the symbol's kind:
/// constants are SCREAMING_SNAKE, every other type-level name is CamelCase
/// (general form §3 R7).
fn check_case(target: &Symbol, new_name: &str) -> Result<(), RenameError> {
    if target.kind == SymbolKind::Const {
        if !is_screaming_snake(new_name) {
            return Err(RenameError::CaseConvention(format!(
                "`{new_name}` is not SCREAMING_SNAKE_CASE — a constant name must be"
            )));
        }
    } else if !is_camel_case(new_name) {
        return Err(RenameError::CaseConvention(format!(
            "`{new_name}` is not CamelCase — a type name must be"
        )));
    }
    Ok(())
}

/// Whether `name` is UpperCamelCase: a leading ASCII uppercase letter and only
/// ASCII alphanumerics after (no underscores).
pub(crate) fn is_camel_case(name: &str) -> bool {
    name.chars().next().is_some_and(|c| c.is_ascii_uppercase())
        && name.chars().all(|c| c.is_ascii_alphanumeric())
}

/// Whether `name` is SCREAMING_SNAKE_CASE: a leading ASCII uppercase letter and
/// only uppercase letters, digits, and underscores.
fn is_screaming_snake(name: &str) -> bool {
    name.chars().next().is_some_and(|c| c.is_ascii_uppercase())
        && name
            .chars()
            .all(|c| c.is_ascii_uppercase() || c.is_ascii_digit() || c == '_')
}

/// The package in `packages` named `name`, if loaded.
pub(crate) fn package_named(
    db: &dyn salsa::Database,
    packages: &[Package],
    name: &str,
) -> Option<Package> {
    packages
        .iter()
        .copied()
        .find(|package| *package.name(db) == name)
}

/// Whether `package` has its own declaration named `name`.
pub(crate) fn declares(
    db: &dyn salsa::Database,
    ws: Workspace,
    std: Package,
    package: Package,
    name: &str,
) -> bool {
    let package_name = package.name(db);
    let system = ridl_sem::rsdl::check_system(db, ws, std);
    system
        .systems
        .iter()
        .map(|d| (&d.package, &d.name))
        .chain(system.components.iter().map(|d| (&d.package, &d.name)))
        .chain(system.distributions.iter().map(|d| (&d.package, &d.name)))
        .chain(system.deployments.iter().map(|d| (&d.package, &d.name)))
        .any(|(owner, declared)| owner == package_name && declared.name == name)
        || resolve_package(db, ws, package, std)
            .symbols
            .values()
            .any(|symbol| symbol.name == name && symbol.package == *package_name)
}

/// Whether `symbol` is declared in the embedded `ridl.std` package — a built-in
/// source with no editable file, so it cannot be a rename target.
fn is_builtin(db: &dyn salsa::Database, std: Package, symbol: &Symbol) -> bool {
    symbol.package == *std.name(db)
}

/// Whether an import path binds `target`: its final segment is the target's name
/// and the package path is the target's package.
fn import_binds(qualified: &SyntaxNode, target: &Symbol) -> bool {
    let segments = nav::qualified_segments(qualified);
    let Some((base, path)) = segments.split_last() else {
        return false;
    };
    base == &target.name && path.join(".") == target.package
}

/// Whether an `import` of `package` binds `name`, under its alias or, with no
/// alias, under the last segment of its path. An import whose path `skip`
/// accepts is not counted: that is the import the rename rewrites, so what it
/// binds now does not decide the collision.
pub(crate) fn imports_bind(
    db: &dyn salsa::Database,
    package: Package,
    name: &str,
    skip: impl Fn(&SyntaxNode) -> bool,
) -> bool {
    package.files(db).iter().any(|file| {
        nav::source_file(db, *file).imports().any(|import| {
            let Some(qualified) = import.qualified_name() else {
                return false;
            };
            if skip(qualified.syntax()) {
                return false;
            }
            let bound = match import.alias() {
                Some(alias) => alias.syntax().text().to_string(),
                None => nav::qualified_segments(qualified.syntax())
                    .last()
                    .cloned()
                    .unwrap_or_default(),
            };
            bound == name
        })
    })
}
