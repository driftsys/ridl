//! The build refusal of nested interface members (ADR-0037 decision 7).
//!
//! The IR dumps and the codegen model carry a nested member, and the catalog
//! descriptor lists each of its instances as a row; no other emit and no
//! codegen plugin generates one yet. The build entry point refuses a
//! unit that holds one when the build asks for such an emit or runs a
//! plugin, before any generator runs and before any file is written.

use ridl_core::diag::{DiagCode, Diagnostic, FileId, Severity, Span};
use ridl_ir::v2;

use super::sites::SiteIndex;

/// Whether any interface shape of `packages` holds a nested member.
pub(crate) fn has_nested_member(packages: &[&v2::Package]) -> bool {
    packages
        .iter()
        .any(|package| nested_members(package).next().is_some())
}

/// One RIDL-167 for each nested member of `packages`, at the member's name.
/// `refused` names what the build refused: the first `--emit` value that
/// does not generate nested members, as the CLI spells it, or
/// `codegen plugin <name>`. `ridl.std` holds no interface, so it draws none.
pub(crate) fn nested_refusals(
    packages: &[&v2::Package],
    sites: &SiteIndex,
    refused: &str,
) -> Vec<Diagnostic> {
    let mut refusals = Vec::new();
    for package in packages {
        for (shape, member, nested) in nested_members(package) {
            let primary = sites
                .member(&package.name, shape, &member.name)
                .unwrap_or(Span {
                    file: FileId::DETACHED,
                    range: Default::default(),
                });
            refusals.push(Diagnostic {
                code: DiagCode::RIDL_167,
                severity: Severity::Error,
                message: format!(
                    "nested interface members are not generated for `{refused}` yet: \
                     `{shape}.{}` nests `{}`, so this build wrote nothing — build with an \
                     emit that generates them, or remove the member (driftsys/ridl#1512)",
                    member.name, nested.interface_ref,
                ),
                primary,
                labels: Vec::new(),
                fixits: Vec::new(),
            });
        }
    }
    refusals
}

/// The nested members of a package, each with the name of the shape that
/// declares it and the member itself.
fn nested_members(
    package: &v2::Package,
) -> impl Iterator<Item = (&str, &v2::Decl, &v2::NestedMember)> {
    package.shapes().flat_map(|shape| {
        shape
            .interface
            .interactions
            .iter()
            .filter_map(move |member| match &member.kind {
                Some(v2::decl::Kind::NestedMember(nested)) => Some((shape.name, member, nested)),
                _ => None,
            })
    })
}
