//! Pure type-reference and dependency queries over checked IR, and over the
//! syntax trees for the uses that the IR does not name.
use crate::query::{self, Item, NameInput, find};
use crate::snapshot::{Snapshot, ToolError};
use crate::types::{Location, OverlayInput, WorkspaceStatus};
use ridl_core::InputFile;
use ridl_core::db::parse_file;
use ridl_ir::v2::decl;
use ridl_sem::expr::is_screaming_snake;
use ridl_syntax::ast::{AstNode, AttrBlock, Attribute, Literal, MemberExpr, PathExpr};
use ridl_syntax::{SyntaxKind, SyntaxNode};
use ridlc::deps::{component_requires, package_edges};
use rmcp::schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};

#[derive(Debug, Serialize, JsonSchema)]
#[schemars(crate = "rmcp::schemars")]
pub struct ReferencesOutput {
    pub target: String,
    pub references: Vec<Reference>,
    pub workspace: WorkspaceStatus,
}
#[derive(Serialize, JsonSchema, Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
#[schemars(crate = "rmcp::schemars")]
#[serde(rename_all = "snake_case")]
pub enum ReferenceKind {
    Declaration,
    Interface,
    Service,
    Component,
}

#[derive(Debug, Serialize, JsonSchema)]
#[schemars(crate = "rmcp::schemars")]
pub struct Reference {
    pub package: String,
    pub declaration: String,
    pub kind: ReferenceKind,
    pub interaction: Option<String>,
    pub location: Option<Location>,
}
#[derive(Debug, Deserialize, JsonSchema)]
#[schemars(crate = "rmcp::schemars")]
pub struct DependenciesInput {
    /// The workspace root, a package directory or a source file, relative to the server's working directory unless absolute.
    pub path: String,
    /// Optional unsaved source files to apply without writing them to disk.
    pub overlays: Option<Vec<OverlayInput>>,
    /// An optional package name that filters the result to that workspace package.
    pub package: Option<String>,
}
#[derive(Debug, Serialize, JsonSchema)]
#[schemars(crate = "rmcp::schemars")]
pub struct DependenciesOutput {
    pub packages: Vec<PackageDeps>,
    pub workspace: WorkspaceStatus,
}
#[derive(Debug, Serialize, JsonSchema)]
#[schemars(crate = "rmcp::schemars")]
pub struct PackageDeps {
    pub name: String,
    pub imports: Vec<String>,
    pub depends_on: Vec<String>,
    pub dependents: Vec<String>,
}

/// References of an MCP query item, using the shared canonical IR walk.
pub fn references_of(own_package: &str, item: Item<'_>) -> Vec<(Option<String>, String)> {
    match item {
        Item::Decl(decl) => ridlc::deps::references_of(own_package, decl),
        Item::Interface(interface) => ridlc::deps::references_of(own_package, interface),
        Item::Service(service) => ridlc::deps::references_of(own_package, service),
    }
}
fn items(package: &ridl_ir::v2::Package) -> impl Iterator<Item = Item<'_>> {
    package
        .decls
        .iter()
        .map(Item::Decl)
        .chain(
            package
                .shapes()
                .filter(|shape| !shape.is_inline())
                .map(|shape| Item::Interface(shape.interface)),
        )
        .chain(package.services.iter().map(Item::Service))
}
/// The name of a declaration or interaction node, as written.
fn node_name(node: &SyntaxNode) -> Option<String> {
    node.children()
        .find(|child| matches!(child.kind(), SyntaxKind::Name | SyntaxKind::DottedName))
        .map(|name| {
            name.descendants_with_tokens()
                .filter_map(|element| element.into_token())
                .filter(|token| !token.kind().is_trivia())
                .map(|token| token.text().to_string())
                .collect()
        })
}

fn is_interaction(node: &SyntaxNode) -> bool {
    matches!(
        node.kind(),
        SyntaxKind::SignalDef
            | SyntaxKind::EventDef
            | SyntaxKind::CommandDef
            | SyntaxKind::QueryDef
            | SyntaxKind::FixedDef
    )
}

/// Whether a contract clause reads the name of `path` as a parameter, a signal
/// or `result`, and not as a package declaration (expr-core §6). Only a
/// `require` reads the signals. `result` always hides a constant. It hides an
/// enum in an `ensure` only: a `require` has no `result` value, so there the
/// checker resolves the base of `result.MEMBER` to an enum named `result` that
/// no parameter or signal hides.
fn is_shadowed(path: &SyntaxNode, name: &str, is_constant: bool) -> bool {
    let in_require = path
        .ancestors()
        .find_map(Attribute::cast)
        .is_some_and(|attribute| attribute.require_token().is_some());
    if name == "result" && (is_constant || !in_require) {
        return true;
    }
    let Some(interaction) = path.ancestors().find(is_interaction) else {
        return false;
    };
    let parameter = interaction
        .descendants()
        .filter(|node| node.kind() == SyntaxKind::Param)
        .any(|node| node_name(&node).as_deref() == Some(name));
    parameter
        || (in_require
            && path
                .ancestors()
                .find_map(AttrBlock::cast)
                .and_then(|block| block.syntax().parent()?.parent())
                .is_some_and(|body| {
                    body.children()
                        .filter(|node| node.kind() == SyntaxKind::SignalDef)
                        .any(|node| node_name(&node).as_deref() == Some(name))
                }))
}

/// The uses of a constant or enum of `package` in the package at `index`,
/// as `(declaration, interaction)`, read from the source. Constants occur in
/// named literals and contract paths; enums occur in enum member accesses.
fn source_uses(
    snap: &Snapshot,
    index: usize,
    package: &str,
    name: &str,
    is_constant: bool,
) -> Vec<(String, Option<String>)> {
    let own = &snap.output.checked[index].ir.name;
    let resolution = &snap.output.resolutions[index];
    // Every use is inside a declaration, so the files that declare a symbol of
    // the package are all the files that can hold a use.
    let mut files: Vec<InputFile> = Vec::new();
    for symbol in resolution.symbols.values().filter(|s| &s.package == own) {
        if !files.contains(&symbol.file) {
            files.push(symbol.file);
        }
    }
    let mut uses = Vec::new();
    for file in files {
        for node in parse_file(&snap.db, file).syntax().descendants() {
            let token = if is_constant && let Some(literal) = Literal::cast(node.clone()) {
                literal.ident_token()
            } else {
                PathExpr::cast(node.clone())
                    .filter(|path| {
                        is_constant
                            || path
                                .syntax()
                                .parent()
                                .and_then(MemberExpr::cast)
                                .and_then(|member| member.member_token())
                                .is_some_and(|token| is_screaming_snake(token.text()))
                    })
                    .and_then(|path| path.name_token())
                    .filter(|token| !is_shadowed(&node, token.text(), is_constant))
            };
            let Some(token) = token else { continue };
            if !resolution
                .symbols
                .get(token.text())
                .is_some_and(|s| s.package == package && s.name == name)
            {
                continue;
            }
            let declaration = node
                .ancestors()
                .find(|a| {
                    a.parent()
                        .is_some_and(|p| p.kind() == SyntaxKind::SourceFile)
                })
                .and_then(|top| node_name(&top));
            if let Some(declaration) = declaration {
                let interaction = node
                    .ancestors()
                    .find(is_interaction)
                    .and_then(|i| node_name(&i));
                uses.push((declaration, interaction));
            }
        }
    }
    uses
}

pub fn references(snap: &Snapshot, input: &NameInput) -> Result<ReferencesOutput, ToolError> {
    let found = find(snap, &input.name, input.from.as_deref())?;
    let target = found.item.canonical_name(&found.package);
    let mut references = Vec::new();
    let is_constant = matches!(
        found.item,
        Item::Decl(d) if matches!(d.kind, Some(decl::Kind::ConstDef(_)))
    );
    let is_enum = matches!(
        found.item,
        Item::Decl(d) if matches!(d.kind, Some(decl::Kind::EnumDef(_)))
    );
    for (i, checked) in snap.output.checked.iter().enumerate() {
        let source_uses = if is_constant || is_enum {
            source_uses(snap, i, &found.package, found.item.name(), is_constant)
        } else {
            Vec::new()
        };
        for item in items(&checked.ir) {
            let mut pairs: BTreeSet<_> = references_of(&checked.ir.name, item)
                .into_iter()
                .filter_map(|(interaction, reference)| (reference == target).then_some(interaction))
                .collect();
            pairs.extend(
                source_uses
                    .iter()
                    .filter(|(declaration, _)| match item {
                        // A service is named in the IR with its package.
                        Item::Service(service) => {
                            service.name == format!("{}.{declaration}", checked.ir.name)
                        }
                        _ => item.name() == declaration,
                    })
                    .map(|(_, interaction)| interaction.clone()),
            );
            for interaction in pairs {
                let location = if matches!(item, Item::Service(_)) {
                    None
                } else {
                    snap.output.resolutions[i]
                        .symbols
                        .get(item.name())
                        .filter(|s| s.package == checked.ir.name)
                        .map(|s| snap.location(s.file, s.range))
                };
                references.push(Reference {
                    package: checked.ir.name.clone(),
                    declaration: item.name().into(),
                    kind: match item {
                        Item::Decl(_) => ReferenceKind::Declaration,
                        Item::Interface(_) => ReferenceKind::Interface,
                        Item::Service(_) => ReferenceKind::Service,
                    },
                    interaction,
                    location,
                });
            }
        }
    }
    if let Some(system) = &snap.output.system {
        let components: BTreeSet<_> = component_requires(system)
            .into_iter()
            .filter_map(|(package, declaration, reference)| {
                (reference == target).then_some((package, declaration))
            })
            .collect();
        for (package, declaration) in components {
            references.push(Reference {
                package,
                declaration,
                kind: ReferenceKind::Component,
                interaction: None,
                location: None,
            });
        }
    }
    references.sort_by(|a, b| {
        (&a.package, &a.declaration, &a.interaction, &a.kind).cmp(&(
            &b.package,
            &b.declaration,
            &b.interaction,
            &b.kind,
        ))
    });
    Ok(ReferencesOutput {
        target,
        references,
        workspace: snap.status(),
    })
}
pub fn dependencies(
    snap: &Snapshot,
    input: &DependenciesInput,
) -> Result<DependenciesOutput, ToolError> {
    if let Some(package) = &input.package
        && !snap.output.checked.iter().any(|c| &c.ir.name == package)
    {
        return Err(ToolError::Request(format!(
            "no package `{package}` in this workspace; packages: {}",
            query::packages(snap)
        )));
    }
    let edges = package_edges(&snap.output.checked, snap.output.system.as_ref());
    let mut dependents: BTreeMap<&str, BTreeSet<&str>> = BTreeMap::new();
    for (own, targets) in &edges {
        for target in targets {
            dependents.entry(target).or_default().insert(own);
        }
    }
    let mut packages: Vec<_> = snap
        .output
        .checked
        .iter()
        .enumerate()
        .map(|(i, checked)| PackageDeps {
            name: checked.ir.name.clone(),
            imports: snap.output.imports[i].keys().cloned().collect(),
            depends_on: edges[&checked.ir.name].iter().cloned().collect(),
            dependents: dependents
                .get(checked.ir.name.as_str())
                .into_iter()
                .flat_map(|names| names.iter().map(|name| name.to_string()))
                .collect(),
        })
        .collect();
    packages.sort_by(|a, b| a.name.cmp(&b.name));
    if let Some(package) = &input.package {
        packages.retain(|p| &p.name == package);
    }
    Ok(DependenciesOutput {
        packages,
        workspace: snap.status(),
    })
}
#[cfg(test)]
mod tests {
    use super::*;
    use crate::snapshot::{
        snapshot,
        tests::{fixture, without_missing_docs},
    };
    use crate::types::OverlayInput;
    fn input(name: &str) -> NameInput {
        NameInput {
            path: fixture("ws"),
            overlays: None,
            name: name.into(),
            from: None,
        }
    }
    fn snap() -> Snapshot {
        snapshot(&fixture("ws"), &[]).unwrap()
    }
    fn pairs(output: &ReferencesOutput) -> Vec<(&str, &str, Option<&str>)> {
        output
            .references
            .iter()
            .map(|r| {
                (
                    r.package.as_str(),
                    r.declaration.as_str(),
                    r.interaction.as_deref(),
                )
            })
            .collect()
    }
    #[test]
    fn references_to_a_struct() {
        let out = references(&snap(), &input("Reading")).unwrap();
        assert_eq!(
            pairs(&out),
            [
                ("fx.a", "Outcome", None),
                ("fx.b", "Status", Some("reading"))
            ]
        );
    }
    #[test]
    fn references_through_an_alias() {
        let out = references(&snap(), &input("fx.a.Level")).unwrap();
        assert_eq!(
            pairs(&out),
            [
                ("fx.a", "Reading", None),
                ("fx.b", "Status", Some("setLevel"))
            ]
        );
        let out = references(&snap(), &input("fx.b.Level")).unwrap();
        assert_eq!(pairs(&out), [("fx.b", "Status", Some("outcome"))]);
    }
    #[test]
    fn a_declaration_referring_twice_is_reported_once() {
        let path = format!("{}/a/a.ridl", fixture("ws"));
        let source = std::fs::read_to_string(&path).unwrap()
            + "\nstruct Pair {\n  x: Health\n  y: Health\n}\n";
        let snap = snapshot(&fixture("ws"), &[OverlayInput { path, source }]).unwrap();
        let out = references(&snap, &input("Health")).unwrap();
        assert_eq!(
            out.references
                .iter()
                .filter(|r| r.declaration == "Pair")
                .count(),
            1
        );
    }
    #[test]
    fn references_from_services() {
        let out = references(&snap(), &input("Status")).unwrap();
        assert_eq!(pairs(&out), [("fx.b", "fx.b.StatusService", None)]);
        assert!(out.references[0].location.is_none());
        let out = references(&snap(), &input("Speed")).unwrap();
        assert_eq!(
            pairs(&out),
            [
                ("fx.b", "Status", Some("speed")),
                ("fx.b", "fx.b.Diag", Some("readSpeed"))
            ]
        );
        assert!(out.references[1].location.is_none());
        assert_eq!(out.references[1].kind, ReferenceKind::Service);
    }
    #[test]
    fn interactions_referring_to_the_same_target_are_separate_pairs() {
        let path = format!("{}/b/b.ridl", fixture("ws"));
        let source = std::fs::read_to_string(&path).unwrap().replace(
            "  fixed softwareVersion: Version",
            "  query readSpeed(sample: Speed): Speed @[..100ms]\n  fixed softwareVersion: Version",
        );
        let snap = without_missing_docs(
            snapshot(&fixture("ws"), &[OverlayInput { path, source }]).unwrap(),
        );
        assert_eq!(snap.status().errors, 0);
        assert_eq!(snap.status().warnings, 0);
        let out = references(&snap, &input("Speed")).unwrap();
        assert_eq!(
            pairs(&out),
            [
                ("fx.b", "Status", Some("readSpeed")),
                ("fx.b", "Status", Some("speed")),
                ("fx.b", "fx.b.Diag", Some("readSpeed"))
            ]
        );
    }

    /// The nested interface is referenced by the interface that nests it, at
    /// the member's name (ADR-0037).
    #[test]
    fn references_to_a_nested_interface() {
        let path = format!("{}/a/a.ridl", fixture("ws"));
        let source = std::fs::read_to_string(&path).unwrap()
            + "\ninterface NestedWidget {}\ninterface NestedScreen {\n  slots : [NestedWidget; 5]\n}\n";
        let snap = without_missing_docs(
            snapshot(&fixture("ws"), &[OverlayInput { path, source }]).unwrap(),
        );
        assert_eq!(snap.status().errors, 0, "{:?}", snap.output.diagnostics);
        let out = references(&snap, &input("fx.a.NestedWidget")).unwrap();
        assert_eq!(pairs(&out), [("fx.a", "NestedScreen", Some("slots"))]);
    }

    #[test]
    fn fallible_returns_report_both_named_types() {
        let interface: ridl_ir::v2::Interface = serde_json::from_value(serde_json::json!({
            "name": "Status",
            "interactions": [{"name":"read", "queryDef": {"returnType":{"fallible":{"ok":"fx.a.Speed", "err":"Failure"}}}}]
        })).unwrap();
        let mut found = references_of("fx.b", Item::Interface(&interface));
        found.sort();
        assert_eq!(
            found,
            [
                (Some("read".into()), "fx.a.Speed".into()),
                (Some("read".into()), "fx.b.Failure".into())
            ]
        );
    }

    #[test]
    fn dependencies_of_the_fixture() {
        let out = dependencies(
            &snap(),
            &DependenciesInput {
                path: fixture("ws"),
                overlays: None,
                package: None,
            },
        )
        .unwrap();
        let a = out.packages.iter().find(|p| p.name == "fx.a").unwrap();
        assert_eq!(a.dependents, ["fx.b"]);
        let b = out.packages.iter().find(|p| p.name == "fx.b").unwrap();
        assert_eq!(b.depends_on, ["fx.a"]);
        let sub = out.packages.iter().find(|p| p.name == "fx.a.sub").unwrap();
        assert!(sub.depends_on.is_empty());
        assert!(sub.dependents.is_empty());
        assert!(
            out.packages
                .iter()
                .all(|p| !p.depends_on.iter().any(|n| n == "ridl.std"))
        );
    }
    #[test]
    fn dependencies_report_manifest_imports_and_preserve_the_filtered_graph() {
        let copy = crate::snapshot::tests::TempWorkspace::copy("ws");
        for (member, imports) in [
            ("a", "alpha = \"https://192.0.2.1/alpha.git\""),
            (
                "b",
                "zeta = \"https://192.0.2.1/zeta.git\"\nbeta = \"https://192.0.2.1/beta.git\"",
            ),
        ] {
            let manifest = copy.0.join(member).join("ridl.toml");
            let source = std::fs::read_to_string(&manifest).unwrap();
            std::fs::write(manifest, format!("{source}\n[imports]\n{imports}\n")).unwrap();
        }
        let path = copy.0.to_str().unwrap();
        let snap = snapshot(path, &[]).unwrap();
        let out = dependencies(
            &snap,
            &DependenciesInput {
                path: path.into(),
                overlays: None,
                package: None,
            },
        )
        .unwrap();
        assert_eq!(
            out.packages
                .iter()
                .map(|p| (
                    &*p.name,
                    p.imports.iter().map(String::as_str).collect::<Vec<_>>()
                ))
                .collect::<Vec<_>>(),
            [
                ("fx.a", vec!["alpha"]),
                ("fx.a.sub", vec!["alpha"]),
                ("fx.b", vec!["beta", "zeta"])
            ]
        );
        let filtered = dependencies(
            &snap,
            &DependenciesInput {
                path: path.into(),
                overlays: None,
                package: Some("fx.a".into()),
            },
        )
        .unwrap();
        assert_eq!(filtered.packages.len(), 1);
        assert_eq!(filtered.packages[0].name, "fx.a");
        assert_eq!(filtered.packages[0].dependents, ["fx.b"]);
        assert_eq!(filtered.packages[0].imports, ["alpha"]);
    }
    #[test]
    fn dependencies_preserve_unresolved_qualified_references() {
        let path = format!("{}/a/a.ridl", fixture("ws"));
        let source = std::fs::read_to_string(&path).unwrap()
            + "\nstruct MissingRefs {\n  external: ext.Thing\n  nested: foreign.deep.Thing\n  local: Missing\n}\n";
        let snap = snapshot(&fixture("ws"), &[OverlayInput { path, source }]).unwrap();
        assert!(snap.status().errors > 0);
        assert!(
            snap.output
                .diagnostics
                .iter()
                .any(|d| d.code.as_str() == "TYPL-011")
        );
        let out = dependencies(
            &snap,
            &DependenciesInput {
                path: fixture("ws"),
                overlays: None,
                package: Some("fx.a".into()),
            },
        )
        .unwrap();
        assert_eq!(out.packages[0].depends_on, ["ext", "foreign.deep"]);
    }
    #[test]
    fn dependencies_of_an_unknown_package_is_an_error() {
        let error = dependencies(
            &snap(),
            &DependenciesInput {
                path: fixture("ws"),
                overlays: None,
                package: Some("missing".into()),
            },
        )
        .err()
        .unwrap();
        let ToolError::Request(message) = error else {
            panic!("request error")
        };
        assert_eq!(
            message,
            "no package `missing` in this workspace; packages: fx.a, fx.a.sub, fx.b"
        );
    }
    fn rsdl_snap() -> Snapshot {
        let snap = without_missing_docs(snapshot(&fixture("ws-rsdl"), &[]).unwrap());
        assert_eq!(snap.status().errors, 0);
        assert_eq!(snap.status().warnings, 2);
        assert!(snap.output.system.is_some());
        assert!(snap.notes.is_empty());
        snap
    }
    fn deps(snap: &Snapshot, package: Option<&str>) -> DependenciesOutput {
        dependencies(
            snap,
            &DependenciesInput {
                path: snap.root.to_string_lossy().into_owned(),
                overlays: None,
                package: package.map(str::to_string),
            },
        )
        .unwrap()
    }
    #[test]
    fn references_from_components() {
        let out = references(&rsdl_snap(), &input("veh.climate.Seats")).unwrap();
        let rows = serde_json::to_value(&out.references).unwrap();
        assert_eq!(
            rows.as_array()
                .unwrap()
                .iter()
                .map(|r| (
                    r["package"].as_str().unwrap(),
                    r["declaration"].as_str().unwrap(),
                    r["kind"].as_str(),
                    r["interaction"].as_str(),
                ))
                .collect::<Vec<_>>(),
            [
                ("veh.cabin", "ClimateControl", Some("component"), None),
                ("veh.cabin", "Dashboard", Some("component"), None),
                (
                    "veh.climate",
                    "veh.climate.SeatsService",
                    Some("service"),
                    None
                ),
            ]
        );
        assert!(out.references.iter().all(|r| r.location.is_none()));
    }
    #[test]
    fn an_inline_require_is_not_a_reference() {
        let snap = rsdl_snap();
        let mut requires = component_requires(snap.output.system.as_ref().unwrap());
        requires.sort();
        assert_eq!(
            requires,
            [
                (
                    "veh.cabin".into(),
                    "ClimateControl".into(),
                    "veh.climate.Seats".into()
                ),
                (
                    "veh.cabin".into(),
                    "Dashboard".into(),
                    "veh.climate.Climate".into()
                ),
                (
                    "veh.cabin".into(),
                    "Dashboard".into(),
                    "veh.climate.Seats".into()
                ),
                (
                    "veh.cabin".into(),
                    "PhoneApp".into(),
                    "veh.climate.Climate".into()
                ),
            ]
        );
        let out = references(&snap, &input("veh.climate.Temperature")).unwrap();
        assert!(out.references.iter().all(|r| r.declaration != "PhoneApp"));
        assert!(
            out.references
                .iter()
                .any(|r| r.declaration == "veh.climate.Diag")
        );
    }
    #[test]
    fn one_package_keeps_its_workspace_dependents() {
        let out = deps(&rsdl_snap(), Some("veh.climate"));
        assert_eq!(out.packages.len(), 1);
        assert_eq!(out.packages[0].name, "veh.climate");
        assert_eq!(out.packages[0].dependents, ["veh.cabin"]);
    }
    #[test]
    fn dependencies_count_component_requires() {
        let out = deps(&rsdl_snap(), None);
        assert_eq!(
            out.packages
                .iter()
                .find(|p| p.name == "veh.cabin")
                .unwrap()
                .depends_on,
            ["veh.climate"]
        );
        assert_eq!(
            out.packages
                .iter()
                .find(|p| p.name == "veh.climate")
                .unwrap()
                .dependents,
            ["veh.cabin"]
        );
    }
    #[test]
    fn system_package_depends_on_member_component_packages() {
        use std::fs;
        let copy = crate::snapshot::tests::TempWorkspace::copy("ws-rsdl");
        fs::write(
            copy.0.join("ridl.toml"),
            "[workspace]\nmembers = [\"climate\", \"cabin\", \"ops\"]\n",
        )
        .unwrap();
        let cabin = copy.0.join("cabin/cabin.rsdl");
        let text = fs::read_to_string(&cabin).unwrap();
        fs::write(cabin, text.split("system Cabin").next().unwrap()).unwrap();
        fs::create_dir(copy.0.join("ops")).unwrap();
        fs::write(
            copy.0.join("ops/ridl.toml"),
            "[package]\nname = \"veh.ops\"\nversion = \"1.0.0\"\n",
        )
        .unwrap();
        fs::write(copy.0.join("ops/ops.rsdl"), "package veh.ops\nimport veh.climate.Climate\nimport veh.cabin.Dashboard\nimport veh.cabin.ClimateControl\nimport veh.cabin.SeatHeating\n\ncomponent Monitor {\n  requires Climate\n}\n\nsystem Ops {\n  Monitor\n  Dashboard\n  ClimateControl\n  SeatHeating\n}\n").unwrap();
        let snap = without_missing_docs(snapshot(copy.0.to_str().unwrap(), &[]).unwrap());
        assert_eq!(snap.status().errors, 0);
        assert_eq!(snap.status().warnings, 2);
        let references = references(&snap, &input("veh.climate.Seats")).unwrap();
        assert_eq!(
            pairs(&references),
            [
                ("veh.cabin", "ClimateControl", None),
                ("veh.cabin", "Dashboard", None),
                ("veh.climate", "veh.climate.SeatsService", None),
            ]
        );
        assert!(references.workspace.notes.is_empty());
        let out = deps(&snap, Some("veh.ops"));
        assert!(out.workspace.notes.is_empty());
        assert_eq!(out.packages[0].depends_on, ["veh.cabin", "veh.climate"]);
        for package in [None, Some("veh.cabin")] {
            let graph = deps(&snap, package);
            let cabin = graph
                .packages
                .iter()
                .find(|p| p.name == "veh.cabin")
                .unwrap();
            assert_eq!(cabin.dependents, ["veh.ops"]);
        }
    }
    #[test]
    fn no_lowered_system_draws_the_rsdl_note() {
        let path = format!("{}/cabin/cabin.rsdl", fixture("ws-rsdl"));
        let disk = std::fs::read_to_string(&path).unwrap();
        let snap = snapshot(
            &fixture("ws-rsdl"),
            &[OverlayInput {
                path,
                source: disk.split("system Cabin").next().unwrap().into(),
            }],
        )
        .unwrap();
        assert!(snap.output.system.is_none());
        let out = references(&snap, &input("veh.climate.Seats")).unwrap();
        assert!(out.workspace.notes.iter().any(|n| n == "rsdl uses were not counted, because no system was lowered: the workspace declares no `system`, or an error in its closure blocked the lowering; run ridl_check on the same path to see which"));
        assert_eq!(deps(&snap, None).workspace.notes, out.workspace.notes);
        let rows = serde_json::to_value(&out.references).unwrap();
        assert!(
            rows.as_array()
                .unwrap()
                .iter()
                .all(|r| r["kind"] != "component")
        );
    }
    #[test]
    fn an_error_blocking_system_lowering_draws_the_rsdl_note() {
        let path = format!("{}/cabin/cabin.rsdl", fixture("ws-rsdl"));
        let disk = std::fs::read_to_string(&path).unwrap();
        let snap = snapshot(
            &fixture("ws-rsdl"),
            &[OverlayInput {
                path,
                source: disk.replacen("requires Seats", "requires MissingInterface", 1),
            }],
        )
        .unwrap();
        assert!(snap.status().errors > 0);
        assert!(snap.output.system.is_none());
        let out = references(&snap, &input("veh.climate.Seats")).unwrap();
        assert!(out.workspace.notes.iter().any(|n| n == "rsdl uses were not counted, because no system was lowered: the workspace declares no `system`, or an error in its closure blocked the lowering; run ridl_check on the same path to see which"));
        assert_eq!(deps(&snap, None).workspace.notes, out.workspace.notes);
        assert!(
            deps(&snap, Some("veh.cabin")).packages[0]
                .depends_on
                .is_empty()
        );
        assert!(
            out.references
                .iter()
                .all(|r| r.kind != ReferenceKind::Component)
        );
    }
    #[test]
    fn existing_references_carry_their_kind() {
        let out = references(&snap(), &input("Reading")).unwrap();
        let rows = serde_json::to_value(&out.references).unwrap();
        assert_eq!(rows[0]["package"], "fx.a");
        assert_eq!(rows[0]["declaration"], "Outcome");
        assert_eq!(rows[0]["kind"], "declaration");
        assert_eq!(rows[1]["package"], "fx.b");
        assert_eq!(rows[1]["declaration"], "Status");
        assert_eq!(rows[1]["kind"], "interface");
    }

    #[test]
    fn declaration_references_have_locations() {
        let out = references(&snap(), &input("Reading")).unwrap();
        assert_eq!(
            serde_json::to_value(&out.references[0].location).unwrap(),
            crate::snapshot::tests::name_location("a/a.ridl", "union Outcome", "Outcome")
        );
        assert_eq!(
            serde_json::to_value(&out.references[1].location).unwrap(),
            crate::snapshot::tests::name_location("b/b.ridl", "interface Status", "Status")
        );
    }
    #[test]
    fn references_through_backing_enums_and_pattern_consts() {
        let out = references(&snap(), &input("Health")).unwrap();
        assert!(pairs(&out).contains(&("fx.a", "HealthSet", None)));
        let out = references(&snap(), &input("HEALTH_PATTERN")).unwrap();
        assert_eq!(pairs(&out), [("fx.a", "HealthCode", None)]);
    }

    #[test]
    fn dependencies_preserve_all_workspace_dependents_before_package_filtering() {
        let snap = snapshot(
            &fixture("ws"),
            &[OverlayInput {
                path: format!("{}/a/sub/sub.ridl", fixture("ws")),
                source: "package fx.a.sub\nimport fx.a.Reading\nstruct Sample {\n  reading: Reading\n}\n".into(),
            }],
        ).unwrap();
        assert_eq!(snap.status().errors, 0);
        for package in [None, Some("fx.a")] {
            let output = deps(&snap, package);
            let a = output.packages.iter().find(|p| p.name == "fx.a").unwrap();
            assert_eq!(a.dependents, ["fx.a.sub", "fx.b"]);
        }
    }

    /// The references of the constant `k.p.{name}` in the `ws-const` fixture.
    fn constant_references(snap: &Snapshot, name: &str) -> Vec<(String, String, Option<String>)> {
        let input = NameInput {
            path: fixture("ws-const"),
            overlays: None,
            name: format!("k.p.{name}"),
            from: None,
        };
        references(snap, &input)
            .unwrap()
            .references
            .into_iter()
            .map(|r| (r.package, r.declaration, r.interaction))
            .collect()
    }

    /// One row for each place where a source names a value constant.
    #[test]
    fn references_to_a_value_constant() {
        const P: &str = "k.p";
        const Q: &str = "k.q";
        type Row = (
            &'static str,
            &'static [(&'static str, &'static str, Option<&'static str>)],
        );
        const ROWS: &[Row] = &[
            ("TYPE_INIT", &[(P, "TypeInit", None)]),
            ("RANGE_MIN", &[(P, "RangeMin", None)]),
            ("RANGE_MAX", &[(P, "RangeMax", None)]),
            ("RANGE_STEP", &[(P, "RangeStep", None)]),
            ("LENGTH", &[(P, "Length", None)]),
            ("LENGTH_MIN", &[(P, "LengthRange", None)]),
            ("LENGTH_MAX", &[(P, "LengthRange", None)]),
            ("ARRAY_COUNT", &[(P, "ArrayCount", None)]),
            ("ARRAY_MAX", &[(P, "ArrayMax", None)]),
            ("MAP_COUNT", &[(P, "MapCount", None)]),
            ("TUPLE_BOUND", &[(P, "TupleBound", None)]),
            ("TEXT_INIT", &[(P, "TextInit", None)]),
            ("FIELD_INIT", &[(P, "FieldInit", None)]),
            ("COPIED", &[(P, "COPY", None)]),
            ("SIGNAL_INIT", &[(P, "Control", Some("level"))]),
            ("COMMAND_REQUIRE", &[(P, "Control", Some("set"))]),
            ("QUERY_REQUIRE", &[(P, "Control", Some("get"))]),
            ("QUERY_ENSURE", &[(P, "Control", Some("get"))]),
            ("SERVICE_INIT", &[(P, "k.p.Inline", Some("level"))]),
            ("SERVICE_REQUIRE", &[(P, "k.p.Inline", Some("set"))]),
            // The parameter of the same name hides the constant.
            ("PARAMETER", &[]),
            // A `require` reads the signal of the same name; an `ensure` reads
            // no signal, so it reads the constant.
            ("HIDDEN", &[(P, "Control", Some("read"))]),
            // In an `ensure`, `result` is the result of the query.
            ("result", &[]),
            // A doc link is not a use.
            ("DOC_ONLY", &[]),
            ("UNUSED", &[]),
            // A regex constant that is the value of another constant.
            ("PATTERN_COPIED", &[(P, "PATTERN_COPY", None)]),
            (
                "PATTERN_BOTH",
                &[(P, "Matched", None), (P, "PATTERN_TEXT", None)],
            ),
            // `k.q` declares a constant of the same name.
            ("SHARED", &[(P, "SharedBound", None)]),
            // A parameter hides the name in its own interaction only.
            ("PARAMETER_ELSEWHERE", &[(P, "Names", Some("second"))]),
            // A `require` reads no event, so it reads the constant.
            ("EVENT_NAME", &[(P, "Names", Some("third"))]),
            // `k.q` declares a type of the same name as the user.
            ("TWIN", &[(P, "Twin", None), (Q, "TwinUser", None)]),
            ("SECOND_FILE", &[(P, "k.p.Second", Some("level"))]),
            ("IMPORTED_BOUND", &[(Q, "Bound", None)]),
            ("ALIASED_COUNT", &[(Q, "Counted", None)]),
            ("IMPORTED_INIT", &[(Q, "Started", None)]),
            ("ALIASED_REQUIRE", &[(Q, "Remote", Some("set"))]),
        ];
        let snap = snapshot(&fixture("ws-const"), &[]).unwrap();
        assert_eq!(snap.status().errors, 0, "{:?}", snap.output.diagnostics);
        let wrong: Vec<String> = ROWS
            .iter()
            .filter_map(|(name, expected)| {
                let expected: Vec<_> = expected
                    .iter()
                    .map(|(p, d, i)| (p.to_string(), d.to_string(), i.map(str::to_string)))
                    .collect();
                let found = constant_references(&snap, name);
                (found != expected).then(|| format!("{name}: {found:?}"))
            })
            .collect();
        assert!(wrong.is_empty(), "wrong rows:\n{}", wrong.join("\n"));
    }

    #[test]
    fn enum_clause_references() {
        let snap = snapshot(&fixture("ws-const"), &[]).unwrap();
        assert_eq!(snap.status().errors, 0, "{:?}", snap.output.diagnostics);
        let gear = references(&snap, &input("k.p.Gear")).unwrap();
        assert_eq!(
            pairs(&gear),
            [
                ("k.p", "Shifts", Some("apply")),
                ("k.p", "Shifts", Some("check")),
                ("k.p", "Shifts", Some("gear")),
                ("k.p", "Shifts", Some("set")),
                ("k.p", "Shifts", Some("shift")),
                ("k.p", "k.p.Inline", Some("check")),
                ("k.p", "k.p.Inline", Some("shift")),
                ("k.q", "Remote", Some("aliasCheck")),
                ("k.q", "Remote", Some("shift")),
            ]
        );
        let mode = references(&snap, &input("k.p.Mode")).unwrap();
        assert_eq!(
            pairs(&mode),
            [
                ("k.q", "Remote", Some("check")),
                ("k.q", "Remote", Some("direct"))
            ]
        );
    }

    #[test]
    fn enum_clause_shadowing() {
        let path = format!("{}/p/p.ridl", fixture("ws-const"));
        let source = std::fs::read_to_string(&path)
            .unwrap()
            .replace("const result : Level = 1", "enum result { ON = 1 }")
            + "
interface Shadow {
  signal Mode : Level @[1s..2s]
  command signalShadow() [ require Mode.ON == Mode.ON ] @[..1s]
  query visible() : Level [ ensure result >= 0 && Mode.ON == Mode.ON ] @[..1s]
  query parameterShadow(Mode : Level) : Level [ ensure result >= 0 && Mode.ON == Mode.ON ] @[..1s]
  command resultHead() [ require result.ON == result.ON ] @[..1s]
  query resultEnsure() : Level [ ensure result >= 0 && result.ON == result.ON ] @[..1s]
  query tupleField() : (min : Level, max : Level) [ ensure result.min >= 0 ] @[..1s]
  command otherType() [ require Code.ON == Code.ON ] @[..1s]
}
interface Bare {
  command bareEnum() [ require Mode == Mode ] @[..1s]
  command requireParameter(Mode : Level) [ require Mode.ON == Mode.ON ] @[..1s]
  signal enumInit : Level = Mode @[1s..2s]
}
interface ResultParameter {
  command parameterResult(result : Level) [ require result.ON == result.ON ] @[..1s]
}
interface ResultSignal {
  signal result : Level @[1s..2s]
  command signalResult() [ require result.ON == result.ON ] @[..1s]
}
service ShadowService {
  signal Mode : Level @[1s..2s]
  command signalShadow() [ require Mode.ON == Mode.ON ] @[..1s]
}
";
        let q_path = format!("{}/q/q.ridl", fixture("ws-const"));
        let q_source = std::fs::read_to_string(&q_path).unwrap()
            + "
interface AliasShadow {
  command byAlias(RemoteGear : Level) [ require RemoteGear.PARK == RemoteGear.PARK ] @[..1s]
  command byDeclaredName(Gear : Level) [ require RemoteGear.PARK == RemoteGear.PARK ] @[..1s]
}
";
        let overlays = [(path, source), (q_path, q_source)]
            .map(|(path, source)| OverlayInput { path, source });
        let snap = snapshot(&fixture("ws-const"), &overlays).unwrap();
        let gear = references(&snap, &input("k.p.Gear")).unwrap();
        assert_eq!(
            pairs(&gear)
                .into_iter()
                .filter(|(_, declaration, _)| *declaration == "AliasShadow")
                .collect::<Vec<_>>(),
            [("k.q", "AliasShadow", Some("byDeclaredName"))]
        );
        let mode = references(&snap, &input("k.p.Mode")).unwrap();
        assert_eq!(
            pairs(&mode),
            [
                ("k.p", "Shadow", Some("visible")),
                ("k.q", "Remote", Some("check")),
                ("k.q", "Remote", Some("direct")),
            ]
        );
        let result = references(&snap, &input("k.p.result")).unwrap();
        assert_eq!(pairs(&result), [("k.p", "Shadow", Some("resultHead"))]);
        let code = references(&snap, &input("k.p.Code")).unwrap();
        assert_eq!(pairs(&code), [("k.p", "MapCount", None)]);
    }

    #[test]
    fn result_hides_a_constant_in_a_require() {
        let path = format!("{}/p/p.ridl", fixture("ws-const"));
        let source = std::fs::read_to_string(&path).unwrap()
            + "
interface ResultConstant {
  command c() [ require result == 1 ] @[..1s]
}
";
        let snap = snapshot(&fixture("ws-const"), &[OverlayInput { path, source }]).unwrap();
        assert_eq!(constant_references(&snap, "result"), []);
    }

    #[test]
    fn a_used_constant_and_an_unused_one_give_different_answers() {
        let snap = snapshot(&fixture("ws-const"), &[]).unwrap();
        assert_ne!(
            constant_references(&snap, "FIELD_INIT"),
            constant_references(&snap, "UNUSED")
        );
    }

    #[test]
    fn a_constant_use_carries_its_kind_and_location() {
        let out = references(
            &snapshot(&fixture("ws-const"), &[]).unwrap(),
            &NameInput {
                path: fixture("ws-const"),
                overlays: None,
                name: "k.p.SIGNAL_INIT".into(),
                from: None,
            },
        )
        .unwrap();
        let rows = serde_json::to_value(&out.references).unwrap();
        assert_eq!(rows[0]["kind"], "interface");
        assert!(
            rows[0]["location"]["path"]
                .as_str()
                .unwrap()
                .ends_with("ws-const/p/p.ridl")
        );
        let source = std::fs::read_to_string(format!("{}/p/p.ridl", fixture("ws-const"))).unwrap();
        let line = source
            .lines()
            .position(|line| line == "interface Control {")
            .unwrap()
            + 1;
        assert_eq!(rows[0]["location"]["start"]["line"], line);
    }
}
