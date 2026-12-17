//! The build refusal of nested interface members (ADR-0037 decision 7).
//!
//! The IR dumps, the codegen model and the codegen request carry a nested
//! member, the catalog descriptor lists each of its instances as a row, the
//! deployment descriptor does so for each instance of a deployed interface, the
//! Rust emit generates its views, and the proto3, FlatBuffers and podbuf emits
//! write nothing for the member; no other emit generates one yet, and a codegen
//! plugin is sent one only when its `[backend.<name>]` table sets
//! `nested-members = true`. The build entry point refuses a unit that holds one
//! when the build asks for such an emit or runs a plugin whose table does not
//! set the key (RIDL-167), and
//! refuses, for the Rust emit, a nested member whose interface the Rust face
//! cannot reach (RIDL-168), before any generator runs and before any artifact
//! is written.

use ridl_core::diag::{DiagCode, Diagnostic, FileId, Severity, Span};
use ridl_ir::v2;

use super::sites::SiteIndex;

/// Whether any interface shape of `packages` holds a nested member.
pub(crate) fn has_nested_member(packages: &[&v2::Package]) -> bool {
    packages
        .iter()
        .any(|package| nested_members(package).next().is_some())
}

/// What a nested-member build refused: an in-tree emit, or a plugin whose
/// table does not set `nested-members = true`.
pub(crate) enum Refused {
    /// The first `--emit` value that does not generate nested members, as the
    /// CLI spells it.
    Emit(String),
    /// The first plugin, in command-line order, whose table does not set the
    /// key: its executable name and the language that names its table.
    Plugin { name: String, language: String },
}

/// One RIDL-167 for each nested member of `packages`, at the member's name.
/// `ridl.std` holds no interface, so it draws none.
pub(crate) fn nested_refusals(
    packages: &[&v2::Package],
    sites: &SiteIndex,
    refused: &Refused,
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
                message: match refused {
                    Refused::Emit(emit) => format!(
                        "nested interface members are not generated for `{emit}` yet: \
                         `{shape}.{}` nests `{}`, so this build wrote nothing — build with an \
                         emit that generates them, or remove the member (driftsys/ridl#1512)",
                        member.name, nested.interface_ref,
                    ),
                    Refused::Plugin { name, language } => format!(
                        "nested interface members are not sent to codegen plugin `{name}`: \
                         `{shape}.{}` nests `{}`, and `[backend.{language}]` does not set \
                         `nested-members = true`, so this build wrote nothing — set the key \
                         if the plugin reads nested slots (`InteractionSlot.nested`), or \
                         remove the member (driftsys/ridl#1512)",
                        member.name, nested.interface_ref,
                    ),
                },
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

/// One RIDL-168 for each stream member and each upload of an interface that a
/// nested member of `packages` names, at the stream member: the Rust face of
/// a nested interface carries no stream yet (driftsys/ridl#1516). A target
/// member is reported once, however many nested members name its interface;
/// the message names the first of them.
pub(crate) fn nested_stream_refusals(
    packages: &[&v2::Package],
    sites: &SiteIndex,
) -> Vec<Diagnostic> {
    let mut reported: Vec<(String, String, String)> = Vec::new();
    let mut refusals = Vec::new();
    for package in packages {
        for (shape, member, nested) in nested_members(package) {
            let Some((target_package, target)) = resolve(packages, package, &nested.interface_ref)
            else {
                continue;
            };
            for interaction in &target.interface.interactions {
                let Some(what) = stream_kind(interaction) else {
                    continue;
                };
                let key = (
                    target_package.name.clone(),
                    target.name.to_string(),
                    interaction.name.clone(),
                );
                if reported.contains(&key) {
                    continue;
                }
                reported.push(key);
                refusals.push(Diagnostic {
                    code: DiagCode::RIDL_168,
                    severity: Severity::Error,
                    message: format!(
                        "`{target}.{stream}` is {what} of `{target}`, which `{shape}.{nested}` \
                         nests, and stream members and uploads of a nested interface are not \
                         generated yet, so this build wrote nothing (driftsys/ridl#1516)",
                        target = target.name,
                        stream = interaction.name,
                        nested = member.name,
                    ),
                    primary: site(sites.member(
                        &target_package.name,
                        target.name,
                        &interaction.name,
                    )),
                    labels: Vec::new(),
                    fixits: Vec::new(),
                });
            }
        }
    }
    refusals
}

/// One RIDL-168 for each nested member of `packages` whose interface the
/// Rust emitter skips, at the member: the outer face would name the nested
/// interface's items, which the generated crate does not hold. `skipped` is
/// `ridl_backend_rust::skipped_interfaces` over the build's scope, so a
/// nested interface of another package of the unit is seen as well.
pub(crate) fn nested_skip_refusals(
    packages: &[&v2::Package],
    skipped: &[ridl_backend_rust::SkippedInterface],
    sites: &SiteIndex,
) -> Vec<Diagnostic> {
    let mut refusals = Vec::new();
    for package in packages {
        for (shape, member, nested) in nested_members(package) {
            let Some((target_package, target)) = resolve(packages, package, &nested.interface_ref)
            else {
                continue;
            };
            let Some(skip) = skipped.iter().find(|skip| {
                skip.nests.is_none()
                    && skip.package == target_package.name
                    && skip.name == target.name
            }) else {
                continue;
            };
            refusals.push(Diagnostic {
                code: DiagCode::RIDL_168,
                severity: Severity::Error,
                message: format!(
                    "`{shape}.{}` nests `{}`, which the Rust emitter skips, so the face of \
                     `{shape}` cannot reach it and this build wrote nothing: {}",
                    member.name, nested.interface_ref, skip.reason,
                ),
                primary: site(sites.member(&package.name, shape, &member.name)),
                labels: Vec::new(),
                fixits: Vec::new(),
            });
        }
    }
    refusals
}

/// The span `found` names, or a detached one.
fn site(found: Option<Span>) -> Span {
    found.unwrap_or(Span {
        file: FileId::DETACHED,
        range: Default::default(),
    })
}

/// The interface a nested member of `home` names, among `packages`, with the
/// package that declares it: a bare name in `home`, a qualified `pkg.Name`
/// in the package of that name.
fn resolve<'p>(
    packages: &[&'p v2::Package],
    home: &'p v2::Package,
    reference: &str,
) -> Option<(&'p v2::Package, v2::InterfaceShape<'p>)> {
    let (package, name) = match reference.rsplit_once('.') {
        Some((package, name)) => (*packages.iter().find(|p| p.name == package)?, name),
        None => (home, reference),
    };
    let shape = package
        .shapes()
        .find(|shape| shape.service.is_none() && shape.name == name)?;
    Some((package, shape))
}

/// How a RIDL-168 names `interaction` when it carries a stream: `a stream
/// member` for a query whose reply is a stream, `an upload` for a call with a
/// stream parameter, and `None` for a member with no stream.
fn stream_kind(interaction: &v2::Decl) -> Option<&'static str> {
    let is_stream = |ty: Option<&v2::FieldType>| {
        ty.is_some_and(|ty| matches!(ty.kind, Some(v2::field_type::Kind::Stream(_))))
    };
    let (params, reply) = match interaction.kind.as_ref()? {
        v2::decl::Kind::CommandDef(command) => (&command.params, false),
        v2::decl::Kind::QueryDef(query) => (
            &query.params,
            matches!(
                query.return_type.as_ref().and_then(|ret| ret.kind.as_ref()),
                Some(v2::return_type::Kind::Value(ty)) if is_stream(Some(ty))
            ),
        ),
        _ => return None,
    };
    if params.iter().any(|param| is_stream(param.r#type.as_ref())) {
        Some("an upload")
    } else if reply {
        Some("a stream member")
    } else {
        None
    }
}
