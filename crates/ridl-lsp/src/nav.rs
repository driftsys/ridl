//! Name-resolution navigation: the shared cursor-to-symbol lookup that hover,
//! goto-definition, and find-references all consume.
//!
//! [`symbol_at`] maps a byte offset in a file to the identifier token under it
//! and resolves that token to its declared [`Symbol`] — through imports,
//! qualified references, and the implicit `ridl.std` — reusing the resolver's
//! own package-local view ([`resolve_package`]). Goto-definition returns the
//! symbol's declaration site or the parameter, signal or enum member named in
//! a contract clause; [`find_references`] walks every file of every
//! loaded package and keeps the references that resolve to the same symbol,
//! so the result is name-resolution based, never a textual match. The task 24
//! rename feature reuses [`symbol_at`] for the same reason.
//!
//! A doc link or an `@see` target (ADR-0026) is a reference too, read off
//! the comment rather than the tree: [`resolve_doc_link_at`] resolves the one
//! under the cursor and [`doc_link_references`] finds every one that names a
//! symbol, both through the resolver the checker uses for TYPL-401.

use ridl_core::db::{InputFile, parse_file};
use ridl_core::package::{Package, Workspace, package_of};
use ridl_sem::docs::{self, LinkCandidate};
use ridl_sem::{LinkTarget, Resolution, Symbol, resolve_doc_link, resolve_package};
use ridl_syntax::ast::{
    AstNode, Attribute, Expr, Import, MemberExpr, ParamList, PathExpr, PredicateKind,
    QualifiedName, ServiceDef, SignalDef, SourceFile,
};
use ridl_syntax::{SyntaxKind, SyntaxNode, SyntaxToken};
use rowan::{TextRange, TextSize, TokenAtOffset};

use crate::doc;

/// A cursor resolved to its declared symbol.
///
/// `symbol` is the declaration the cursor names, at its definition site
/// (`symbol.file` + `symbol.range`). `reference` is the span of the reference
/// the cursor sits in, within the file the cursor was in — what goto-definition
/// highlights and what rename rewrites in place.
#[derive(Debug, Clone)]
pub struct Located {
    pub symbol: Symbol,
    pub reference: TextRange,
}

/// Resolves the identifier at `offset` in `file` (a file of `pkg`) to its
/// declared [`Symbol`], or `None` when the cursor is not on a resolvable
/// reference.
///
/// `std` is the embedded `ridl.std` package, threaded in exactly as
/// [`resolve_package`] takes it. A cursor on a type reference, a named-constant
/// reference, a constant or enum used in a contract clause, or a declaration's
/// own name resolves; a cursor on a field name,
/// enum value, or union arm does not (those are not top-level symbols — hover
/// reads their ordinal directly from the IR instead).
pub fn symbol_at(
    db: &dyn salsa::Database,
    ws: Workspace,
    std: Package,
    pkg: Package,
    file: InputFile,
    offset: TextSize,
) -> Option<Located> {
    let source = source_file(db, file);
    let token = identifier_at(source.syntax(), offset)?;
    let resolution = resolve_package(db, ws, pkg, std);
    let reference = reference_at(&token, &resolution)?;
    let symbol = resolve_reference(db, ws, std, pkg, &resolution, &reference)?;
    Some(Located {
        symbol,
        reference: reference.range,
    })
}

/// Resolves a cursor sitting on the imported-symbol segment of an `import`
/// statement to the declared [`Symbol`] the import binds.
///
/// [`symbol_at`] returns `None` inside an import path — `reference_at` skips
/// tokens under a [`SyntaxKind::Import`] ancestor, because an import line is not
/// a reference the resolver walks. Rename still has to start from the import
/// line (the cursor is often there), so this entry point resolves the final
/// path segment (`import veh.common.Speed` → the `Speed` in `veh.common`) the
/// same way a qualified reference resolves, and reports the segment span rename
/// rewrites in place. A cursor on a package-path segment (`common`) is not an
/// imported symbol and yields `None` — package rename is out of scope.
pub fn import_at(
    db: &dyn salsa::Database,
    ws: Workspace,
    std: Package,
    pkg: Package,
    file: InputFile,
    offset: TextSize,
) -> Option<Located> {
    let source = source_file(db, file);
    let token = identifier_at(source.syntax(), offset)?;
    let import = token.parent_ancestors().find_map(Import::cast)?;
    let qualified = import.qualified_name()?;
    // The imported symbol is the last non-`.` token of the path; the alias
    // (`as VS`) is a separate `Name` child, so it is never this token.
    let last = last_segment_token(&qualified)?;
    if last.text_range() != token.text_range() {
        return None;
    }
    let reference = Reference {
        segments: qualified_segments(qualified.syntax()),
        range: last.text_range(),
    };
    let resolution = resolve_package(db, ws, pkg, std);
    let symbol = resolve_reference(db, ws, std, pkg, &resolution, &reference)?;
    Some(Located {
        symbol,
        reference: last.text_range(),
    })
}

/// The imported service name under the cursor, excluding package and alias tokens.
pub(crate) fn service_import_at(
    db: &dyn salsa::Database,
    ws: Workspace,
    std: Package,
    pkg: Package,
    file: InputFile,
    offset: TextSize,
) -> Option<Located> {
    import_at(db, ws, std, pkg, file, offset)
        .filter(|located| located.symbol.kind == ridl_sem::SymbolKind::Service)
}

/// The final path segment token of a qualified name — its last non-trivia,
/// non-`.` token. This is the imported symbol name in an `import` path and the
/// referenced name in a qualified reference (the only part rename rewrites).
pub(crate) fn last_segment_token(qualified: &QualifiedName) -> Option<SyntaxToken> {
    qualified
        .syntax()
        .children_with_tokens()
        .filter_map(|element| element.into_token())
        .filter(|token| !token.kind().is_trivia() && token.kind() != SyntaxKind::Dot)
        .last()
}

/// Every reference across `packages` that resolves to the same symbol as
/// `target` (same package and name), as `(file, span)` pairs in package and
/// source order.
///
/// The declaration site is not included — a references request that wants it
/// (LSP `context.includeDeclaration`) adds `target`'s own location itself. Each
/// reference is resolved through [`resolve_package`], so a name that shadows the
/// target in another package is correctly excluded.
pub fn find_references(
    db: &dyn salsa::Database,
    ws: Workspace,
    std: Package,
    packages: &[Package],
    target: &Symbol,
) -> Vec<(InputFile, TextRange)> {
    let mut out = Vec::new();
    for &pkg in packages {
        let resolution = resolve_package(db, ws, pkg, std);
        for &file in pkg.files(db) {
            let source = source_file(db, file);
            if target.kind == ridl_sem::SymbolKind::Service {
                for import in source.imports() {
                    let Some(token) = import
                        .qualified_name()
                        .and_then(|name| last_segment_token(&name))
                    else {
                        continue;
                    };
                    if let Some(located) =
                        service_import_at(db, ws, std, pkg, file, token.text_range().start())
                        && located.symbol.package == target.package
                        && located.symbol.name == target.name
                    {
                        out.push((file, located.reference));
                    }
                }
            }
            for reference in references_in(
                &source,
                target.kind == ridl_sem::SymbolKind::Service,
                &resolution,
            ) {
                if let Some(symbol) = resolve_reference(db, ws, std, pkg, &resolution, &reference)
                    && symbol.package == target.package
                    && symbol.name == target.name
                {
                    out.push((file, reference.range));
                }
            }
        }
    }
    if target.kind == ridl_sem::SymbolKind::Service {
        let system = ridl_sem::rsdl::check_system(db, ws, std);
        let target = ridl_sem::rsdl::Target::Service(format!("{}.{}", target.package, target.name));
        out.extend(
            ridl_sem::rsdl::references(db, ws, std, &system, &target)
                .into_iter()
                .map(|found| (found.reference.site.file, found.range)),
        );
    }
    out
}

/// A doc link or `@see` target under the cursor, resolved (ADR-0026).
#[derive(Debug, Clone)]
pub struct DocLink {
    /// The link as written: its segments and source spans.
    pub candidate: LinkCandidate,
    /// The declaration, and the member of it, the link names.
    pub target: LinkTarget,
}

/// Resolves the doc link or `@see` target at `offset` in `file` (a file of
/// `pkg`), through the doc-link resolver the checker uses, so navigation
/// agrees with TYPL-401: a link the checker reports as broken resolves to
/// nothing here either. `None` outside a doc link or when the link does not
/// resolve.
pub fn resolve_doc_link_at(
    db: &dyn salsa::Database,
    ws: Workspace,
    std: Package,
    pkg: Package,
    file: InputFile,
    offset: TextSize,
) -> Option<DocLink> {
    let source = source_file(db, file);
    let candidate = doc::doc_link_at(&source, offset)?;
    let resolution = resolve_package(db, ws, pkg, std);
    let target = resolve_doc_link(db, ws, std, pkg, &resolution, &candidate.segments).ok()?;
    Some(DocLink { candidate, target })
}

/// Every doc link and `@see` target across `packages` that resolves to the
/// declaration `target` — or to a member of it — as `(file, span)` pairs in
/// package and source order, where the span is the one segment of the link
/// that names the declaration: `Gear` in `[veh.common.Gear.PARK]`. That is
/// the span rename rewrites and find-references reports.
pub fn doc_link_references(
    db: &dyn salsa::Database,
    ws: Workspace,
    std: Package,
    packages: &[Package],
    target: &Symbol,
) -> Vec<(InputFile, TextRange)> {
    let mut out = Vec::new();
    for &pkg in packages {
        let resolution = resolve_package(db, ws, pkg, std);
        for &file in pkg.files(db) {
            let source = source_file(db, file);
            let text = file.text(db);
            for run in doc::doc_runs(&source) {
                let info = docs::scan(&run);
                for candidate in info.links.iter().chain(&info.see) {
                    let Ok(resolved) =
                        resolve_doc_link(db, ws, std, pkg, &resolution, &candidate.segments)
                    else {
                        continue;
                    };
                    if resolved.symbol.package != target.package
                        || resolved.symbol.name != target.name
                    {
                        continue;
                    }
                    if let Some(span) = symbol_segment(candidate, &resolved, text) {
                        out.push((file, span));
                    }
                }
            }
        }
    }
    out
}

/// The span, inside `candidate.target`, of the segment that names the
/// declaration of `resolved`: the last segment for a declaration link, the
/// one before it for a member link. `None` when the written target does not
/// split into the candidate's segments (a target span cut on a character
/// boundary the scanner did not expect).
pub(crate) fn symbol_segment(
    candidate: &LinkCandidate,
    resolved: &LinkTarget,
    text: &str,
) -> Option<TextRange> {
    let span = candidate.target;
    let written = text.get(usize::from(span.start())..usize::from(span.end()))?;
    let parts: Vec<&str> = written.split('.').collect();
    if parts.len() != candidate.segments.len() {
        return None;
    }
    let index = candidate
        .segments
        .len()
        .checked_sub(1 + usize::from(resolved.member.is_some()))?;
    let start: usize = parts[..index].iter().map(|part| part.len() + 1).sum();
    let start = span.start() + TextSize::from(start as u32);
    Some(TextRange::at(
        start,
        TextSize::from(parts[index].len() as u32),
    ))
}

/// A name reference read off the tree: its dot-separated segments (a single
/// segment for a bare name or a named-constant reference; two or more for a
/// qualified `pkg.Name`) and the source span the whole reference occupies.
struct Reference {
    segments: Vec<String>,
    range: TextRange,
}

/// Resolves a [`Reference`] against the referencing package `pkg`'s
/// `resolution`, through the doc-link resolver the checker uses
/// ([`resolve_doc_link`], ADR-0026): a single-segment reference is looked up
/// in the package-local view (locals, imports, then `ridl.std`); a qualified
/// reference resolves its package path through ADR-0002 §5 and reads the
/// named declaration from that package. A reference the resolver reads as a
/// member of a declaration (`Gear.PARK`) is not a symbol, so it yields `None`.
fn resolve_reference(
    db: &dyn salsa::Database,
    ws: Workspace,
    std: Package,
    pkg: Package,
    resolution: &Resolution,
    reference: &Reference,
) -> Option<Symbol> {
    let target = resolve_doc_link(db, ws, std, pkg, resolution, &reference.segments).ok()?;
    target.member.is_none().then_some(target.symbol)
}

/// The declaration site of a canonical doc-link target (ADR-0026):
/// `pkg.Name` names a declaration, `pkg.Name.member` a member of one. The
/// package path is read off the front, so a dotted package name works; `pkg`
/// is the package the cursor is in, which a standalone overlay is found
/// through. A member resolves to its own name inside the declaration, or to
/// the declaration when the member's name is not found there.
pub(crate) fn canonical_site(
    db: &dyn salsa::Database,
    ws: Workspace,
    std: Package,
    pkg: Package,
    target: &str,
) -> Option<(InputFile, TextRange)> {
    let segments: Vec<&str> = target.split('.').collect();
    let declared = |package: &[&str], name: &str| {
        let package = package.join(".");
        let owner = if package == *pkg.name(db) {
            pkg
        } else if package == *std.name(db) {
            std
        } else {
            package_of(db, ws, package.clone())?
        };
        resolve_package(db, ws, owner, std)
            .symbols
            .get(name)
            .filter(|symbol| symbol.package == package)
            .cloned()
    };
    if let [package @ .., name] = segments.as_slice()
        && !package.is_empty()
        && let Some(symbol) = declared(package, name)
    {
        return Some((symbol.file, symbol.range));
    }
    let [package @ .., name, member] = segments.as_slice() else {
        return None;
    };
    if package.is_empty() {
        return None;
    }
    let symbol = declared(package, name)?;
    member_site(db, ws, std, pkg, &symbol, member).or(Some((symbol.file, symbol.range)))
}

/// A service member lives in its inline body or in one of its listed interfaces.
fn member_site(
    db: &dyn salsa::Database,
    ws: Workspace,
    std: Package,
    pkg: Package,
    symbol: &Symbol,
    member: &str,
) -> Option<(InputFile, TextRange)> {
    if let Some(range) = member_name_range(db, symbol, member) {
        return Some((symbol.file, range));
    }
    let source = source_file(db, symbol.file);
    let service = source.services().find(|service| {
        service
            .declared_name()
            .is_some_and(|name| name.text_range() == symbol.range)
    })?;
    let owner = if pkg.name(db) == &symbol.package {
        pkg
    } else {
        package_of(db, ws, symbol.package.clone())?
    };
    let resolution = resolve_package(db, ws, owner, std);
    for shape in service.shapes() {
        let Some(qualified) = shape.qualified_name() else {
            continue;
        };
        let segments = qualified_segments(qualified.syntax());
        let Ok(target) = resolve_doc_link(db, ws, std, owner, &resolution, &segments) else {
            continue;
        };
        if target.symbol.kind == ridl_sem::SymbolKind::Interface
            && let Some(range) = member_name_range(db, &target.symbol, member)
        {
            return Some((target.symbol.file, range));
        }
    }
    None
}

/// The range of the member name `member` inside the declaration whose name is
/// at `symbol.range`: the `Name` of a direct member of the declaration — a
/// field, an enum value, an enumset bit, a union arm or an interaction — that
/// spells `member`. A parameter's name is not a member of the declaration.
fn member_name_range(db: &dyn salsa::Database, symbol: &Symbol, member: &str) -> Option<TextRange> {
    let source = source_file(db, symbol.file);
    let own = match source.syntax().covering_element(symbol.range) {
        rowan::NodeOrToken::Node(node) => node,
        rowan::NodeOrToken::Token(token) => token.parent()?,
    };
    let own = own
        .ancestors()
        .find(|node| matches!(node.kind(), SyntaxKind::Name | SyntaxKind::DottedName))?;
    let declaration = own.parent()?;
    declaration
        .children()
        .filter(|child| is_member_kind(child.kind()))
        .filter_map(|child| {
            child
                .children()
                .find(|node| node.kind() == SyntaxKind::Name)
        })
        .flat_map(|node| node.children_with_tokens().filter_map(|e| e.into_token()))
        .find(|token| token.kind() == SyntaxKind::Ident && token.text() == member)
        .map(|token| token.text_range())
}

/// Whether a node of `kind` is a direct member of a declaration body.
fn is_member_kind(kind: SyntaxKind) -> bool {
    matches!(
        kind,
        SyntaxKind::FieldDef
            | SyntaxKind::EnumValue
            | SyntaxKind::EnumSetBit
            | SyntaxKind::UnionArm
            | SyntaxKind::SignalDef
            | SyntaxKind::EventDef
            | SyntaxKind::CommandDef
            | SyntaxKind::QueryDef
            | SyntaxKind::FixedDef
    )
}

/// A contract path binds either a local value or a package declaration.
enum ClauseBinding<'a> {
    Local(Option<TextRange>),
    Symbol(&'a Symbol),
}

/// The local binding of a name in a clause. The checker uses
/// `ridl_sem::expr::infer_path` for values and `enum_type_head` for enum heads.
/// Even a value outside the expression subset shadows a package symbol.
fn clause_local(path: &PathExpr, name: &str, enum_head: bool) -> Option<ClauseBinding<'static>> {
    let attribute = path.syntax().ancestors().find_map(Attribute::cast)?;
    let predicate = attribute.predicate_kind()?;
    let interaction = attribute.syntax().parent()?.parent()?;
    if let Some(params) = interaction.children().find_map(ParamList::cast) {
        for param in params.params() {
            if let Some(declared) = param.name().and_then(|name| name.ident_token())
                && declared.text() == name
                && param.param_type().is_some()
            {
                return Some(ClauseBinding::Local(Some(declared.text_range())));
            }
        }
    }
    // The checker reserves this name for value reads, even without a result. In
    // an `ensure` it is the return value, which also hides an enum.
    if name == "result" && (!enum_head || predicate == PredicateKind::Ensure) {
        return Some(ClauseBinding::Local(None));
    }
    if predicate == PredicateKind::Require {
        for signal in interaction.parent()?.children().filter_map(SignalDef::cast) {
            if let Some(declared) = signal.name().and_then(|name| name.ident_token())
                && declared.text() == name
                && signal.payload().is_some()
            {
                return Some(ClauseBinding::Local(Some(declared.text_range())));
            }
        }
    }
    None
}

fn is_enum_head(path: &PathExpr) -> bool {
    path.syntax()
        .parent()
        .and_then(MemberExpr::cast)
        .and_then(|member| member.member_token())
        .is_some_and(|token| {
            let name = token.text();
            name.starts_with(|c: char| c.is_ascii_uppercase())
                && !name.chars().any(|c| c.is_ascii_lowercase())
        })
}

/// Follow the binding order of `ridl_sem::expr::infer_path` and
/// `ridl_sem::expr::enum_type_head` (expr-core §6).
fn clause_binding<'a>(path: &PathExpr, resolution: &'a Resolution) -> Option<ClauseBinding<'a>> {
    path.syntax()
        .ancestors()
        .find_map(Attribute::cast)?
        .predicate_kind()?;
    let token = path.name_token()?;
    let name = token.text();
    let symbol = resolution.symbols.get(name);
    if symbol.is_some_and(|symbol| symbol.kind == ridl_sem::SymbolKind::Enum)
        && is_enum_head(path)
        && clause_local(path, name, true).is_none()
    {
        return symbol.map(ClauseBinding::Symbol);
    }
    if let Some(local) = clause_local(path, name, false) {
        return Some(local);
    }
    symbol
        .filter(|symbol| symbol.kind == ridl_sem::SymbolKind::Const)
        .map(ClauseBinding::Symbol)
}

/// Whether replacing a clause reference with a new name would bind a local value.
pub(crate) fn clause_name_collision(
    db: &dyn salsa::Database,
    file: InputFile,
    range: TextRange,
    new_name: &str,
    kind: ridl_sem::SymbolKind,
) -> bool {
    let source = source_file(db, file);
    let Some(path) = identifier_at(source.syntax(), range.start())
        .filter(|token| token.text_range() == range)
        .and_then(|token| token.parent())
        .and_then(PathExpr::cast)
    else {
        return false;
    };
    clause_local(&path, new_name, kind == ridl_sem::SymbolKind::Enum).is_some()
}

fn clause_reference(path: &PathExpr, resolution: &Resolution) -> Option<Reference> {
    let ClauseBinding::Symbol(_) = clause_binding(path, resolution)? else {
        return None;
    };
    let token = path.name_token()?;
    Some(Reference {
        segments: vec![token.text().to_string()],
        range: token.text_range(),
    })
}

/// The definition site of a local value or enum member used in a clause.
pub(crate) fn clause_definition(
    db: &dyn salsa::Database,
    ws: Workspace,
    std: Package,
    pkg: Package,
    file: InputFile,
    offset: TextSize,
) -> Option<(InputFile, TextRange)> {
    let source = source_file(db, file);
    let token = identifier_at(source.syntax(), offset)?;
    let node = token.parent()?;
    let resolution = resolve_package(db, ws, pkg, std);
    if let Some(path) = PathExpr::cast(node.clone()) {
        return match clause_binding(&path, &resolution)? {
            ClauseBinding::Local(range) => Some((file, range?)),
            ClauseBinding::Symbol(_) => None,
        };
    }
    let member = MemberExpr::cast(node)?;
    if member.member_token()? != token {
        return None;
    }
    let Expr::Path(path) = member.base()? else {
        return None;
    };
    let ClauseBinding::Symbol(symbol) = clause_binding(&path, &resolution)? else {
        return None;
    };
    if symbol.kind != ridl_sem::SymbolKind::Enum {
        return None;
    }
    Some((symbol.file, member_name_range(db, symbol, token.text())?))
}

/// The reference the identifier `token` participates in: a type reference
/// (`QualifiedName`), a named-constant reference (an `Ident` inside a
/// `Literal`), a contract declaration reference (`PathExpr`), or a declaration's
/// own name (a `Name` under a definition). A
/// token inside a `package` or `import` path, or a member name (field, enum
/// value, union arm), is not a resolvable reference and yields `None`.
fn reference_at(token: &SyntaxToken, resolution: &Resolution) -> Option<Reference> {
    for node in token.parent_ancestors() {
        match node.kind() {
            SyntaxKind::PathExpr => return clause_reference(&PathExpr::cast(node)?, resolution),
            SyntaxKind::MemberExpr => return None,
            SyntaxKind::DottedName => {
                let service = ServiceDef::cast(node.parent()?)?;
                let name = service.declared_name()?;
                return Some(Reference {
                    segments: vec![name.text().to_string()],
                    range: name.text_range(),
                });
            }
            SyntaxKind::QualifiedName => {
                if node
                    .ancestors()
                    .any(|a| matches!(a.kind(), SyntaxKind::PackageDecl | SyntaxKind::Import))
                {
                    return None;
                }
                let qualified = QualifiedName::cast(node.clone()).expect("kind checked");
                return Some(Reference {
                    segments: qualified_segments(qualified.syntax()),
                    range: node.text_range(),
                });
            }
            SyntaxKind::Literal => {
                // A named-constant reference used as a bound or a `matches`
                // pattern is a bare `Ident` inside the literal.
                return Some(Reference {
                    segments: vec![token.text().to_string()],
                    range: token.text_range(),
                });
            }
            SyntaxKind::Name => {
                // A declaration's own name resolves to itself; a member name
                // (whose parent is not a top-level definition) does not.
                let parent = node.parent()?;
                if !is_definition(parent.kind()) {
                    return None;
                }
                return Some(Reference {
                    segments: vec![token.text().to_string()],
                    range: node.text_range(),
                });
            }
            _ => {}
        }
    }
    None
}

/// Every type, named-constant and contract declaration reference in the file,
/// in source order. Declaration names and `package`/`import` paths are excluded.
fn references_in(source: &SourceFile, skip_rsdl: bool, resolution: &Resolution) -> Vec<Reference> {
    let mut out = Vec::new();
    for node in source.syntax().descendants() {
        match node.kind() {
            SyntaxKind::PathExpr => {
                if let Some(reference) =
                    PathExpr::cast(node).and_then(|path| clause_reference(&path, resolution))
                {
                    out.push(reference);
                }
            }
            SyntaxKind::QualifiedName => {
                if node.ancestors().any(|a| {
                    matches!(a.kind(), SyntaxKind::PackageDecl | SyntaxKind::Import)
                        || (skip_rsdl && a.kind() == SyntaxKind::Reference)
                }) {
                    continue;
                }
                let qualified = QualifiedName::cast(node.clone()).expect("kind checked");
                out.push(Reference {
                    segments: qualified_segments(qualified.syntax()),
                    range: node.text_range(),
                });
            }
            SyntaxKind::Literal => {
                for token in node.children_with_tokens().filter_map(|e| e.into_token()) {
                    if token.kind() == SyntaxKind::Ident {
                        out.push(Reference {
                            segments: vec![token.text().to_string()],
                            range: token.text_range(),
                        });
                    }
                }
            }
            _ => {}
        }
    }
    out
}

/// The span of the final path segment inside a reference `range` in `file` —
/// the sub-range rename rewrites in place.
///
/// [`find_references`] returns the span of the whole reference: a single name
/// for a bare reference, but the whole `pkg.Name` for a qualified one. Rename
/// must touch only the final `Name` segment, so this narrows a qualified
/// reference to its last token and leaves a bare reference unchanged. Only a
/// token inside `range` counts, so the part of an rsdl instance reference
/// before its instance segment narrows to the component's name.
pub fn final_segment_range(
    db: &dyn salsa::Database,
    file: InputFile,
    range: TextRange,
) -> TextRange {
    let source = source_file(db, file);
    match source.syntax().covering_element(range) {
        rowan::NodeOrToken::Token(token) => token.text_range(),
        rowan::NodeOrToken::Node(node) => node
            .descendants_with_tokens()
            .filter_map(|element| element.into_token())
            .filter(|token| {
                !token.kind().is_trivia()
                    && token.kind() != SyntaxKind::Dot
                    && range.contains_range(token.text_range())
            })
            .last()
            .map(|token| token.text_range())
            .unwrap_or(range),
    }
}

/// The identifier token at `offset`, preferring an `Ident` when the offset
/// lands between two tokens (the boundary of a name and its surrounding
/// punctuation or trivia).
pub(crate) fn identifier_at(root: &SyntaxNode, offset: TextSize) -> Option<SyntaxToken> {
    match root.token_at_offset(offset) {
        TokenAtOffset::None => None,
        TokenAtOffset::Single(token) => Some(token),
        TokenAtOffset::Between(left, right) => {
            if right.kind() == SyntaxKind::Ident {
                Some(right)
            } else if left.kind() == SyntaxKind::Ident {
                Some(left)
            } else {
                Some(right)
            }
        }
    }
}

/// The dot-separated segments of a qualified name (its node), read by token so
/// keyword path segments (`veh.integer`) survive verbatim — the same rule the
/// resolver applies (typl §3.2). Shared by navigation, completion, and rename.
pub(crate) fn qualified_segments(node: &SyntaxNode) -> Vec<String> {
    let mut segments = Vec::new();
    let mut current = String::new();
    for element in node.children_with_tokens() {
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

/// Whether a `Name` node belongs to a package-level declaration.
/// A service uses `DottedName` and is handled through `declared_name` instead.
fn is_definition(kind: SyntaxKind) -> bool {
    matches!(
        kind,
        SyntaxKind::TypeDef
            | SyntaxKind::ConstDef
            | SyntaxKind::StructDef
            | SyntaxKind::EnumDef
            | SyntaxKind::EnumSetDef
            | SyntaxKind::UnionDef
            | SyntaxKind::InterfaceDef
    )
}

/// The parsed [`SourceFile`] of one input, through the memoized parse query.
pub(crate) fn source_file(db: &dyn salsa::Database, file: InputFile) -> SourceFile {
    let parse = parse_file(db, file);
    SourceFile::cast(parse.syntax()).expect("the parser roots every tree in a SourceFile")
}
