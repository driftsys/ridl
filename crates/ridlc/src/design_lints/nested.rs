//! The build refusal of nested interface members (ADR-0037 decision 7).
//!
//! The IR dumps, the codegen model and the codegen request carry a nested
//! member, the catalog descriptor lists each of its instances as a row, the
//! deployment descriptor does so for each instance of a deployed interface, the
//! Rust and TypeScript emits generate its views, and the proto3, FlatBuffers and
//! podbuf emits write nothing for the member; a codegen plugin is sent one only
//! when its `[backend.<name>]` table sets `nested-members = true`. The build
//! entry point refuses a unit that holds one when the build runs a plugin whose
//! table does not set the key (RIDL-167), and refuses, for the Rust and
//! TypeScript emits, a nested member whose interface the generated face cannot
//! reach (RIDL-168; for TypeScript, only a nested member of a declared
//! interface, and a nested interface of another package that gets no codec
//! module), before any generator runs and before any artifact is written.

use ridl_core::diag::{DiagCode, Diagnostic, FileId, Severity, Span};
use ridl_ir::v2;

use super::sites::SiteIndex;

/// Whether any interface shape of `packages` holds a nested member.
pub(crate) fn has_nested_member(packages: &[&v2::Package]) -> bool {
    packages
        .iter()
        .any(|package| nested_members(package).next().is_some())
}

/// A codegen plugin whose `[backend.<language>]` table does not set
/// `nested-members = true`: its executable name and the language that names its
/// table.
pub(crate) struct Refused {
    pub(crate) name: String,
    pub(crate) language: String,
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
                message: format!(
                    "nested interface members are not sent to codegen plugin `{name}`: \
                     `{shape}.{}` nests `{}`, and `[backend.{language}]` does not set \
                     `nested-members = true`, so this build wrote nothing — set the key \
                     if the plugin reads nested slots (`InteractionSlot.nested`), or \
                     remove the member (driftsys/ridl#1512)",
                    member.name,
                    nested.interface_ref,
                    name = refused.name,
                    language = refused.language,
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
    nested_members_in(package, true)
}

/// The nested members of a package, as `nested_members` gives them. A member
/// of an inline service body is left out unless `inline_services` is set: the
/// TypeScript output writes nothing for it (driftsys/ridl#1486).
fn nested_members_in(
    package: &v2::Package,
    inline_services: bool,
) -> impl Iterator<Item = (&str, &v2::Decl, &v2::NestedMember)> {
    package
        .shapes()
        .filter(move |shape| inline_services || shape.service.is_none())
        .flat_map(|shape| {
            shape
                .interface
                .interactions
                .iter()
                .filter_map(move |member| match &member.kind {
                    Some(v2::decl::Kind::NestedMember(nested)) => {
                        Some((shape.name, member, nested))
                    }
                    _ => None,
                })
        })
}

/// One RIDL-168 for each stream member and each upload of an interface that a
/// nested member of `packages` names, at the stream member: the TypeScript
/// client of a nested interface carries no stream yet (driftsys/ridl#1552). The
/// Rust face generates them. A target member is reported once, however many
/// nested members name its interface; the message names the first of them. A
/// nested member of an inline service body does not count: the TypeScript
/// output writes nothing for it (driftsys/ridl#1486).
pub(crate) fn nested_stream_refusals(
    packages: &[&v2::Package],
    sites: &SiteIndex,
) -> Vec<Diagnostic> {
    let mut reported: Vec<(String, String, String)> = Vec::new();
    let mut refusals = Vec::new();
    for package in packages {
        for (shape, member, nested) in nested_members_in(package, false) {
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
                         generated for the TypeScript output yet, so this build wrote nothing \
                         (driftsys/ridl#1552)",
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

/// One RIDL-168 for each nested member of `packages` whose interface is
/// declared by another package than the member's own, when that package gets
/// no TypeScript codec module (`lacks_codec_module` holds for it), at the
/// member: the module of the member's package imports the codec module of the
/// package that declares the interface, and that module is not written. A
/// member of an inline service body is left out, because the TypeScript output
/// writes nothing for it.
pub(crate) fn nested_package_refusals(
    packages: &[&v2::Package],
    sites: &SiteIndex,
    lacks_codec_module: &dyn Fn(&v2::Package) -> bool,
) -> Vec<Diagnostic> {
    let mut refusals = Vec::new();
    for package in packages {
        for (shape, member, nested) in nested_members_in(package, false) {
            let Some((target_package, _)) = resolve(packages, package, &nested.interface_ref)
            else {
                continue;
            };
            if target_package.name == package.name || !lacks_codec_module(target_package) {
                continue;
            }
            refusals.push(Diagnostic {
                code: DiagCode::RIDL_168,
                severity: Severity::Error,
                message: format!(
                    "`{shape}.{}` nests `{}`, which package `{}` declares, and that package gets \
                     no codec module because it has no payload type and no stream call, so the \
                     TypeScript codec module of `{}` cannot reach it and this build wrote nothing",
                    member.name, nested.interface_ref, target_package.name, package.name,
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
