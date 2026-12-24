//! The checker rules of a nested interface member (ridl reference §14.1,
//! ADR-0037): the codes RIDL-159 to RIDL-166.
//!
//! A nested member `name : Interface` or `name : [Interface; N]` shares its
//! body with the interactions. This module checks the member itself; the member
//! loops in the parent module own the namespace rules (RIDL-402, RIDL-149) and
//! the ordinal slot.

use std::collections::HashSet;

use super::*;

/// The interface that a valid nested member names, in the form the lowering
/// reads: the canonical reference, and the count of the indexed form.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct NestedTarget {
    /// The canonical reference of the nested interface, as `canonical_ref`
    /// writes it.
    pub qualified: String,
    /// The count of `[Interface; N]`; `None` for the named form and for a
    /// count that RIDL-165 refused.
    pub count: Option<u32>,
}

/// The greatest count of the indexed form (ridl reference §14.1).
const MAX_COUNT: u64 = 255;

/// Checks one nested member and reports each rule it breaks. Returns the
/// interface it names, with the count of the indexed form, once the type
/// resolves to an interface. The result is `Some` even when another rule
/// (RIDL-159, RIDL-161, RIDL-162 or RIDL-163) refused the member, because the
/// diagnostics, not the result, carry the refusal. It is `None` when the type
/// does not resolve to an interface (RIDL-164, TYPL-011) or did not parse.
/// `outer_public` is false for an `internal` interface, the only body that
/// may nest an `internal` interface (RIDL-162).
pub(super) fn check_nested_member(
    checker: &mut Checker<'_>,
    member: &ast::NestedMemberDef,
    outer_public: bool,
) -> Option<NestedTarget> {
    let member_range = member_name_range(member.name(), member.syntax());

    if let Some(name) = member_name(member.name())
        && !name.starts_with(|first: char| first.is_ascii_lowercase())
    {
        checker.error(
            DiagCode::RIDL_163,
            member_range,
            format!(
                "nested member name `{name}` does not start with a lowercase letter — member \
                 names keep the `camelCase` convention of interactions (ridl §14.1)"
            ),
        );
    }

    if member.timing().is_some() || member.attr_block().is_some() {
        checker.error(
            DiagCode::RIDL_161,
            member_range,
            "a nested member carries no `@` timing and no attribute block, a contract clause \
             included — they belong to the interactions of the nested interface (ridl §14.1)"
                .to_string(),
        );
    }

    let count = check_count(checker, member);

    // A type that did not parse has been reported by the parser.
    let type_node = member
        .member_type()
        .map(|ty| ty.syntax().clone())
        .or_else(|| {
            member
                .syntax()
                .children()
                .find(|child| child.kind() == SyntaxKind::StreamType)
        })?;
    let type_range = type_node.text_range();
    let Some(path) = member.target() else {
        checker.error(
            DiagCode::RIDL_164,
            type_range,
            "the type of a nested member is an interface name or `[Interface; N]` (ridl §14.1)"
                .to_string(),
        );
        return None;
    };

    let written = significant_text(path.syntax());
    let Some(symbol) = checker.lookup_path(&path) else {
        match checker.hidden_package_reason(&path) {
            Some(reason) => checker.error(
                DiagCode::NONE,
                path.syntax().text_range(),
                format!("unresolved reference `{written}`: {reason}"),
            ),
            None => checker.error(
                DiagCode::TYPL_011,
                path.syntax().text_range(),
                format!("unknown type name `{written}`"),
            ),
        }
        return None;
    };
    if symbol.kind != SymbolKind::Interface {
        checker.error(
            DiagCode::RIDL_164,
            type_range,
            format!(
                "the type of a nested member is an interface name or `[Interface; N]`, but \
                 `{written}` names {} (ridl §14.1)",
                kind_noun(symbol.kind),
            ),
        );
        return None;
    }

    // An interface of another unit: `ridl diff` does not compare the
    // interfaces of a remote package, so a change there would alter the wire
    // with no row.
    if let Some(target_package) = checker.package_handle(&symbol.package)
        && target_package.unit(checker.db) != checker.pkg.unit(checker.db)
    {
        checker.error(
            DiagCode::RIDL_166,
            member_range,
            format!(
                "`{written}` is an interface of the unit `{}`, and a nested member names an \
                 interface of its own unit only — a change in another unit would alter the \
                 wire with no `ridl diff` row (ridl §14.1)",
                target_package.unit(checker.db),
            ),
        );
    }

    if outer_public && symbol.internal {
        checker.error(
            DiagCode::RIDL_162,
            member_range,
            format!(
                "a public interface or an inline service shape cannot nest the `internal` \
                 interface `{written}` — the nested instances are public contract surface \
                 (ridl §14.1)"
            ),
        );
    }

    if !nested_targets(checker, &symbol).is_empty() {
        checker.error(
            DiagCode::RIDL_159,
            member_range,
            format!(
                "`{written}` has a nested member, and nesting is one level deep — the member \
                 cannot nest it (ridl §14.1)"
            ),
        );
    } else {
        // With no nested member in the target, no walk can return to the
        // start at depth 1. The walk stays in place so that a later release
        // that raises the depth finds the check wired.
        let edges = |name: &str| -> Vec<String> {
            checker
                .resolution
                .symbols
                .get(name)
                .map(|symbol| {
                    nested_targets(checker, symbol)
                        .into_iter()
                        .map(|target| target.name)
                        .collect()
                })
                .unwrap_or_default()
        };
        if let Some(path) = reaches_itself(&symbol.name, &edges) {
            let (code, message) = cycle_diagnostic(&path);
            checker.error(code, member_range, message);
        }
    }

    Some(NestedTarget {
        qualified: checker.canonical_ref(&symbol),
        count,
    })
}

/// The IR kind of a checked nested member: one zeroed instance for the named
/// form and `count` for the indexed form. The numbering pass fills the numbers
/// from the unit's lock.
pub(super) fn lower_nested_member(target: &NestedTarget) -> v2::NestedMember {
    v2::NestedMember {
        interface_ref: target.qualified.clone(),
        count: target.count,
        instances: (0..target.count.unwrap_or(1))
            .map(|_| v2::NestedInstance::default())
            .collect(),
    }
}

/// Checks the count of the indexed form (RIDL-165) and returns it when valid.
fn check_count(checker: &mut Checker<'_>, member: &ast::NestedMemberDef) -> Option<u32> {
    let bound = member.count()?;
    // A range is a syntax error, reported by the parser.
    if bound.dotdot_token().is_some() {
        return None;
    }
    let literal = bound.min()?;
    // Only an integer literal is a count; the parser reports any other form.
    literal.int_number_token()?;
    let value = checker
        .numeric_literal(&literal)
        .and_then(|value| exact_to_u64(&value));
    match value {
        Some(count @ 1..=MAX_COUNT) => u32::try_from(count).ok(),
        _ => {
            checker.error(
                DiagCode::RIDL_165,
                bound.syntax().text_range(),
                format!(
                    "the count of a nested member is an integer literal from 1 to {MAX_COUNT}, \
                     not `{}` (ridl §14.1)",
                    significant_text(literal.syntax()),
                ),
            );
            None
        }
    }
}

/// The interfaces that the nested members of the interface `symbol` names, in
/// declaration order. A name that does not resolve to an interface is left
/// out: the member that wrote it reports it.
fn nested_targets(checker: &Checker<'_>, symbol: &Symbol) -> Vec<Symbol> {
    let source = source_file(checker.db, symbol.file);
    let Some(interface) = source
        .interfaces()
        .find(|def| name_range(def) == symbol.range)
    else {
        return Vec::new();
    };
    // The member types are written in the view of the package that declares
    // the interface, which can differ from the package being checked.
    let Some(package) = checker.package_handle(&symbol.package) else {
        return Vec::new();
    };
    let view = resolve_package(checker.db, checker.ws, package, checker.std);
    interface
        .members()
        .filter_map(|member| match member {
            ast::InterfaceMember::Nested(nested) => nested.target(),
            _ => None,
        })
        .filter_map(|path| checker.lookup_path_in(&view, &path))
        .filter(|target| target.kind == SymbolKind::Interface)
        .collect()
}

/// A noun phrase for what a symbol names, for the RIDL-164 message.
fn kind_noun(kind: SymbolKind) -> &'static str {
    match kind {
        SymbolKind::Type => "a type",
        SymbolKind::Const => "a constant",
        SymbolKind::Struct => "a struct",
        SymbolKind::Enum => "an enum",
        SymbolKind::EnumSet => "an enum set",
        SymbolKind::Union => "a union",
        SymbolKind::Interface => "an interface",
        SymbolKind::Service => "a service",
    }
}

/// The path that leads from `start` back to `start` through `edges`, or
/// `None` when no walk returns. The path holds `start` at both ends. The walk
/// is depth-independent: it follows the edges until it has seen every name
/// that `start` reaches.
pub(super) fn reaches_itself(
    start: &str,
    edges: &dyn Fn(&str) -> Vec<String>,
) -> Option<Vec<String>> {
    let mut visited: HashSet<String> = HashSet::new();
    let mut path = vec![start.to_string()];
    // One frame per name on the path: the edges not yet followed.
    let mut pending = vec![edges(start).into_iter().rev().collect::<Vec<_>>()];
    while let Some(frame) = pending.last_mut() {
        let Some(next) = frame.pop() else {
            pending.pop();
            path.pop();
            continue;
        };
        if next == start {
            path.push(next);
            return Some(path);
        }
        if visited.insert(next.clone()) {
            pending.push(edges(&next).into_iter().rev().collect());
            path.push(next);
        }
    }
    None
}

/// The code and the message of a nested interface that reaches itself, where
/// `path` is the walk that [`reaches_itself`] returned.
fn cycle_diagnostic(path: &[String]) -> (DiagCode, String) {
    (
        DiagCode::RIDL_160,
        format!(
            "a nested interface cannot reach itself through nested members: {} (ridl §14.1)",
            path.join(" -> "),
        ),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reaches_itself_finds_a_cycle_at_any_depth() {
        let edges = |name: &str| match name {
            "A" => vec!["B".to_string()],
            "B" => vec!["A".to_string()],
            _ => Vec::new(),
        };
        assert_eq!(
            reaches_itself("A", &edges),
            Some(vec!["A".to_string(), "B".to_string(), "A".to_string()]),
        );
        assert_eq!(reaches_itself("C", &edges), None);

        let chain = |name: &str| match name {
            "A" => vec!["B".to_string()],
            "B" => vec!["C".to_string()],
            "C" => vec!["D".to_string()],
            "D" => vec!["A".to_string()],
            _ => Vec::new(),
        };
        assert_eq!(
            reaches_itself("A", &chain).map(|path| path.len()),
            Some(5),
            "a cycle of four names is found",
        );
    }

    #[test]
    fn reaches_itself_ignores_a_cycle_that_does_not_include_the_start() {
        let edges = |name: &str| match name {
            "A" => vec!["B".to_string()],
            "B" => vec!["C".to_string()],
            "C" => vec!["B".to_string()],
            _ => Vec::new(),
        };
        assert_eq!(reaches_itself("A", &edges), None);
    }

    #[test]
    fn ridl_160_is_emitted_for_a_cycle_path() {
        let path = ["A".to_string(), "B".to_string(), "A".to_string()];
        let (code, message) = cycle_diagnostic(&path);
        assert_eq!(code, DiagCode::RIDL_160);
        assert!(message.contains("A -> B -> A"), "got: {message}");
    }
}
