//! The `instances` module of a generated crate: one constant for the number of
//! each instance of the system (rsdl reference §7), and, for each component
//! that has an interface set, a marker type with its attach table.
//!
//! The module is one per crate, because the numbers belong to the root
//! workspace's system and not to one package. `ridlc` calls
//! [`generate_instances_module_with`] once with the lowered system and writes
//! the result beside the crate root. [`generate_instances_module`] is the same
//! module without the marker types.

use std::collections::BTreeMap;

use proc_macro2::{Literal, TokenStream};
use quote::{format_ident, quote};
use ridl_ir::codegen::{ComponentInterfaces, UsedInterface, component_interfaces, v1};
use ridl_ir::v2;

use crate::{
    Ctx, GenerateError, Generated, SkippedInterface, WireEncoding, descriptors, ident, render,
    skipped_interfaces, type_path,
};

/// A module of the tree: the constants and marker types it holds and the
/// modules below it.
#[derive(Default)]
struct Node {
    children: BTreeMap<String, Node>,
    constants: BTreeMap<String, Constant>,
    markers: BTreeMap<String, Marker>,
}

/// One marker type: the qualified name of its component and its items.
struct Marker {
    component: String,
    items: TokenStream,
}

/// One constant: the lock key it comes from, its value, and whether the lock
/// holds no entry for it yet.
struct Constant {
    key: String,
    number: i32,
    provisional: bool,
}

/// The source of the `instances` module for `system`: one
/// `pub const <NAME>: i32 = <number>;` per entry of every component's
/// `numbers`, inside nested `pub mod` blocks named by the component's
/// qualified name.
///
/// A module is named by a segment of the qualified name in snake case, escaped
/// as [`module_segment`](crate::module_segment) escapes a package segment. A
/// constant is named by its instance name in screaming snake case. Refuses a
/// system in which two instances map to one constant path, and names both lock
/// keys.
pub fn generate_instances_module(system: &v2::System) -> Result<Generated, GenerateError> {
    let root = constants_tree(system)?;
    render(items_of(&root, MODULE))
}

/// What the attach part of the `instances` module needs.
pub struct AttachInputs<'a> {
    /// Every package of the crate, to resolve an interface's Rust type. These
    /// are the packages the per-package files are generated over.
    pub packages: &'a [&'a v2::Package],
    /// The descriptor bytes of each catalog, by catalog name.
    pub catalogs: &'a BTreeMap<String, Vec<u8>>,
    /// The encodings the crate's Rust backend emits a codec for. An interface
    /// has a generated type only when the list names an encoding, because the
    /// descriptors are emitted beside the codec.
    pub encodings: &'a [WireEncoding],
}

/// A component that got no marker type, and the interface that caused it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Unattachable {
    /// The component's qualified name.
    pub component: String,
    /// The interface of the component that has no generated Rust type, as the
    /// region map names it: the name relative to its catalog, or the owning
    /// service's global name for an inline interface.
    pub interface: String,
}

/// The `instances` module with its attach tables, and the components that got
/// none.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct InstancesModule {
    /// The source of the module.
    pub generated: Generated,
    /// The components that got no marker type, in system order.
    pub unattachable: Vec<Unattachable>,
}

/// The components of `system` that get no marker type, with the interface that
/// causes it, in system order.
///
/// A component is listed when `encodings` is not empty and the component uses
/// an interface that has no generated Rust type. When the encodings skip every
/// interface, every component that uses one is listed. The result depends on the system, the packages and the encodings
/// only, so a caller can compute it before it has any catalog bytes.
/// [`generate_instances_module_with`] skips exactly these components.
pub fn unattachable_components(
    system: &v2::System,
    packages: &[&v2::Package],
    encodings: &[WireEncoding],
) -> Vec<Unattachable> {
    unattachable_in(system, &mut TypedPaths::new(packages, encodings))
}

fn unattachable_in(system: &v2::System, paths: &mut TypedPaths<'_>) -> Vec<Unattachable> {
    // With no encoding the crate has no descriptor, so no interface has a
    // generated type and nothing is reported: a component is reported when
    // `encodings` names an encoding and the component uses an interface that
    // has none.
    if paths.encodings.is_empty() {
        return Vec::new();
    }
    component_interfaces(system)
        .into_iter()
        .filter_map(|set| {
            let interface = set
                .interfaces
                .iter()
                .find(|used| paths.path_of(&used.key).is_none())?;
            Some(Unattachable {
                component: set.component.clone(),
                interface: interface.key.name.clone(),
            })
        })
        .collect()
}

/// [`generate_instances_module`], plus a marker type for each component.
///
/// A marker type is named by the component's name in Pascal case, in the
/// module of the component, and implements `::ridl_rt::attach::Component`.
/// Its table has one entry per catalog the component uses, with the bytes of
/// the catalog descriptor and one entry per interface with the component's
/// role on it. The bytes are one constant per catalog at the root of the
/// module, named `__CATALOG_<NAME>`. The marker type also implements
/// `::ridl_rt::attach::Requires<I>` for each interface `I` the component
/// requires and `::ridl_rt::attach::Provides<I>` for each it provides, so an
/// interface with the role `Both` gets both.
///
/// An interface with nested members also gets one entry per instance,
/// `InterfaceUse::instance` over its row of `Interface::NESTED`, with the
/// role of the interface. Its own entry and the entries of its instances are
/// in the (number, name) order of the catalog rows. A component provides or
/// requires the outer interface only, so an instance gets no `Provides` or
/// `Requires` impl.
///
/// A component with no interface gets no marker type. A component that uses
/// an interface with no generated Rust type gets none either, and is returned
/// in [`InstancesModule::unattachable`] instead of refused: the backend skips
/// an interface it cannot give a face, whether declared or the inline body of
/// a service. A build with no `encodings` emits no descriptor at all: it gets no
/// marker type and reports no component.
///
/// Refuses a catalog that has no entry in [`AttachInputs::catalogs`], two
/// marker types with one path, a marker type that has the name of an instance
/// constant, and two catalogs that map to one `__CATALOG_*` constant, and names
/// both owners where there are two.
pub fn generate_instances_module_with(
    system: &v2::System,
    attach: &AttachInputs<'_>,
) -> Result<InstancesModule, GenerateError> {
    let mut root = constants_tree(system)?;
    let mut paths = TypedPaths::new(attach.packages, attach.encodings);
    let unattachable = unattachable_in(system, &mut paths);
    let mut catalogs: BTreeMap<String, String> = BTreeMap::new();
    for set in component_interfaces(system) {
        if set.interfaces.is_empty()
            || attach.encodings.is_empty()
            || unattachable
                .iter()
                .any(|entry| entry.component == set.component)
        {
            continue;
        }
        let items = marker_items(&set, &mut paths, attach, &mut catalogs)?;
        let qualified = &set.component;
        let name = ridl_ir::name::pascal_case(qualified.rsplit('.').next().unwrap_or(qualified));
        let mut node = &mut root;
        for segment in qualified.split('.') {
            node = node
                .children
                .entry(ridl_ir::name::snake_case(segment))
                .or_default();
        }
        if let Some(constant) = node.constants.get(&name) {
            return Err(GenerateError {
                message: format!(
                    "the component `{qualified}` gives a marker type `{name}` that has the name \
                     of the constant of instance `{}` in the `instances` module",
                    constant.key
                ),
            });
        }
        if let Some(existing) = node.markers.get(&name) {
            return Err(GenerateError {
                message: format!(
                    "the components `{}` and `{qualified}` both map to the marker type `{name}` \
                     of the `instances` module",
                    existing.component
                ),
            });
        }
        node.markers.insert(
            name,
            Marker {
                component: qualified.clone(),
                items,
            },
        );
    }
    let mut items = items_of(&root, MODULE);
    for (name, catalog) in &catalogs {
        let constant = format_ident!("{name}");
        let bytes = attach.catalogs[catalog]
            .iter()
            .map(|byte| Literal::u8_unsuffixed(*byte));
        let doc = format!(" The bytes of the catalog descriptor of `{catalog}`.");
        items.push(quote! {
            #[doc = #doc]
            #[doc(hidden)]
            pub const #constant: &[u8] = &[#(#bytes),*];
        });
    }
    Ok(InstancesModule {
        generated: render(items)?,
        unattachable,
    })
}

/// The module tree of the instance constants of `system`.
fn constants_tree(system: &v2::System) -> Result<Node, GenerateError> {
    let mut root = Node::default();
    for component in &system.components {
        let qualified = component.qualified_name();
        let mut node = &mut root;
        for segment in qualified.split('.') {
            let segment = ridl_ir::name::snake_case(segment);
            node = node.children.entry(segment).or_default();
        }
        for number in &component.numbers {
            let name = ridl_ir::name::snake_case(&number.instance).to_uppercase();
            let key = format!("{qualified}/{}", number.instance);
            if let Some(existing) = node.constants.get(&name) {
                return Err(GenerateError {
                    message: format!(
                        "the instances `{}` and `{key}` both map to the constant `{name}` of \
                         the `instances` module",
                        existing.key
                    ),
                });
            }
            node.constants.insert(
                name,
                Constant {
                    key,
                    number: number.number,
                    provisional: number.provisional,
                },
            );
        }
    }
    Ok(root)
}

/// The marker type and its `Component` impl for one component, every
/// interface of which has a generated type. Records the constant name of each
/// catalog it embeds in `catalogs`.
fn marker_items(
    set: &ComponentInterfaces,
    paths: &mut TypedPaths<'_>,
    attach: &AttachInputs<'_>,
    catalogs: &mut BTreeMap<String, String>,
) -> Result<TokenStream, GenerateError> {
    // The interfaces of each catalog, in the order of the first appearance of
    // the catalog.
    let mut by_catalog: Vec<(&str, Vec<&UsedInterface>)> = Vec::new();
    for used in &set.interfaces {
        match by_catalog
            .iter_mut()
            .find(|(catalog, _)| *catalog == used.key.catalog)
        {
            Some((_, group)) => group.push(used),
            None => by_catalog.push((&used.key.catalog, vec![used])),
        }
    }
    let module = format_ident!("{MODULE}");
    let mut uses = Vec::new();
    let mut roles = Vec::new();
    let qualified = &set.component;
    let last = qualified.rsplit('.').next().unwrap_or(qualified);
    let name = ident(&ridl_ir::name::pascal_case(last));
    for (catalog, group) in by_catalog {
        if !attach.catalogs.contains_key(catalog) {
            return Err(GenerateError {
                message: format!(
                    "the component `{}` uses catalog `{catalog}`, which has no descriptor bytes",
                    set.component
                ),
            });
        }
        let constant = catalog_constant(catalog);
        match catalogs.get(&constant) {
            Some(owner) if owner != catalog => {
                return Err(GenerateError {
                    message: format!(
                        "the catalogs `{owner}` and `{catalog}` both map to the constant \
                         `{constant}` of the `instances` module"
                    ),
                });
            }
            _ => {
                catalogs.insert(constant.clone(), catalog.to_string());
            }
        }
        let constant = format_ident!("{constant}");
        let first = paths.path_of(&group[0].key);
        for used in &group {
            let path = paths.path_of(&used.key);
            if used.required {
                roles.push(quote! {
                    impl ::ridl_rt::attach::Requires<#path> for #name {}
                });
            }
            if used.provided {
                roles.push(quote! {
                    impl ::ridl_rt::attach::Provides<#path> for #name {}
                });
            }
        }
        let mut entries = Vec::new();
        let mut has_instance = false;
        for used in &group {
            let Some(typed) = paths.typed_of(&used.key) else {
                continue;
            };
            let path = &typed.path;
            let role = match (used.provided, used.required) {
                (true, true) => format_ident!("Both"),
                (true, false) => format_ident!("Provided"),
                (false, _) => format_ident!("Required"),
            };
            // The outer row and the rows of its instances, in the (number,
            // name) order of the catalog rows. `None` is the outer row, and
            // `Some(k)` is the instance `NESTED[k]`.
            let mut rows: Vec<(u32, &str, Option<usize>)> =
                vec![(typed.number, &used.key.name, None)];
            rows.extend(
                typed
                    .nested
                    .iter()
                    .enumerate()
                    .map(|(k, (number, name))| (*number, name.as_str(), Some(k))),
            );
            rows.sort();
            has_instance |= rows.len() > 1;
            entries.extend(rows.into_iter().map(|(_, _, row)| match row {
                None => quote! {
                    ::ridl_rt::attach::InterfaceUse::of::<#path>(::ridl_rt::attach::Role::#role)
                },
                Some(k) => {
                    let k = Literal::usize_unsuffixed(k);
                    quote! {
                        ::ridl_rt::attach::InterfaceUse::instance::<#path>(
                            &<#path as ::ridl_rt::contract::Interface>::NESTED[#k],
                            ::ridl_rt::attach::Role::#role,
                        )
                    }
                }
            }));
        }
        // An instance row borrows an element of `NESTED`, and an index
        // expression is not promoted to a `'static` borrow, so a table with
        // one is a named constant, whose borrow is `'static`.
        let rows = if has_instance {
            quote! {
                {
                    const ROWS: &[::ridl_rt::attach::InterfaceUse] = &[#(#entries),*];
                    ROWS
                }
            }
        } else {
            quote! { &[#(#entries),*] }
        };
        uses.push(quote! {
            ::ridl_rt::attach::CatalogUse::new(
                <#first as ::ridl_rt::contract::Interface>::CATALOG,
                crate::#module::#constant,
                #rows,
            )
        });
    }
    let doc = format!(" The component `{qualified}`.");
    Ok(quote! {
        #[doc = #doc]
        pub struct #name;
        impl ::ridl_rt::attach::Component for #name {
            const CATALOGS: &'static [::ridl_rt::attach::CatalogUse] = &[#(#uses),*];
        }
        #(#roles)*
    })
}

/// The name of the constant that holds the descriptor bytes of `catalog`.
fn catalog_constant(catalog: &str) -> String {
    let name: String = catalog
        .chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() {
                c.to_ascii_uppercase()
            } else {
                '_'
            }
        })
        .collect();
    format!("__CATALOG_{name}")
}

/// The Rust path of the generated type of each interface, resolved against the
/// packages of the crate and cached by package.
struct TypedPaths<'a> {
    packages: &'a [&'a v2::Package],
    encodings: &'a [WireEncoding],
    /// Per package name, the path of each interface shape that the pipeline
    /// gives a descriptor, by the name the shape has in the package: the
    /// declared name of an interface, the global name of an inline service.
    cache: BTreeMap<String, BTreeMap<String, Typed>>,
    /// The shapes of `packages` the pipeline skips, computed on the first
    /// lookup.
    skipped: Option<Vec<SkippedInterface>>,
}

/// The generated type of one interface shape, with the numbers its attach
/// rows need.
#[derive(Clone)]
struct Typed {
    /// The path of the type that implements `::ridl_rt::contract::Interface`.
    path: TokenStream,
    /// The interface number of the shape.
    number: u32,
    /// The number and the catalog row name of each instance of a nested
    /// member of the shape, in the order of the rows of `Interface::NESTED`.
    nested: Vec<(u32, String)>,
}

impl<'a> TypedPaths<'a> {
    fn new(packages: &'a [&'a v2::Package], encodings: &'a [WireEncoding]) -> Self {
        Self {
            packages,
            encodings,
            cache: BTreeMap::new(),
            skipped: None,
        }
    }

    /// The path of the type that implements `::ridl_rt::contract::Interface`
    /// for `key`, or `None` when the pipeline emits none: an interface or an
    /// inline service whose descriptors the pipeline skipped, and every
    /// interface of a build with no encoding.
    fn path_of(&mut self, key: &v1::InterfaceKey) -> Option<TokenStream> {
        self.typed_of(key).map(|typed| typed.path)
    }

    /// The generated type of `key`, as [`TypedPaths::path_of`] finds it, with
    /// its interface number and its nested instances.
    fn typed_of(&mut self, key: &v1::InterfaceKey) -> Option<Typed> {
        let (packages, encodings) = (self.packages, self.encodings);
        let (package, shape) = v2::members_of_unit(&key.catalog, packages)
            .flat_map(|package| package.shapes().map(move |shape| (package, shape)))
            .find(|(package, shape)| {
                shape.is_inline() == key.inline && package.catalog_name(shape) == key.name
            })?;
        let skipped = self
            .skipped
            .get_or_insert_with(|| skipped_interfaces(packages, encodings));
        let typed = self
            .cache
            .entry(package.name.clone())
            .or_insert_with(|| typed_interfaces(package, packages, encodings, skipped));
        typed.get(shape.name).cloned()
    }
}

/// The path of each interface shape of `package` that the pipeline emits a
/// descriptor for, by the name the shape has in the package (see
/// [`TypedPaths`]). `skipped` is [`skipped_interfaces`] over the packages of
/// the crate, so an interface the pipeline skips is absent, and so is an
/// interface that nests a skipped one, which the pipeline refuses.
///
/// The skip decision depends only on the encodings: the descriptor builder
/// reads the model and the encoding list of the context, and the `wasm` and
/// `transcode` options only change what the package items hold.
fn typed_interfaces(
    package: &v2::Package,
    packages: &[&v2::Package],
    encodings: &[WireEncoding],
    skipped: &[SkippedInterface],
) -> BTreeMap<String, Typed> {
    let mut typed = BTreeMap::new();
    if encodings.is_empty() {
        return typed;
    }
    let model = ridl_ir::codegen::lower(package, packages);
    let mut ctx = Ctx::over(&model);
    ctx.encodings = encodings.to_vec();
    if descriptors::catalog_hash(&ctx).is_err() {
        return typed;
    }
    for interface in &model.interfaces {
        let Ok(shape) = descriptors::shape_name(&model, interface) else {
            continue;
        };
        let name = shape.declared();
        let key = match interface.identity.as_ref() {
            Some(v1::interface::Identity::Service(global)) => global.dotted.as_str(),
            _ => name,
        };
        if !skipped
            .iter()
            .any(|skip| skip.package == package.name && skip.name == name)
        {
            let nested = descriptors::nested_rows(interface)
                .into_iter()
                .map(|row| (row.instance.number, row.instance.catalog_name.clone()))
                .collect();
            typed.insert(
                key.to_string(),
                Typed {
                    path: type_path(&format!("{}.{name}", package.name)),
                    number: interface.number,
                    nested,
                },
            );
        }
    }
    typed
}

/// The name `ridlc` mounts the generated module under.
const MODULE: &str = "instances";

/// The items of `node`, whose module is named `parent`. A child module named
/// like its parent (component `veh.adas.Adas` gives `adas::adas`) carries
/// `#[allow(clippy::module_inception)]`, because the generated crate is linted
/// with `-D warnings`.
fn items_of(node: &Node, parent: &str) -> Vec<TokenStream> {
    let mut items = Vec::new();
    for (name, constant) in &node.constants {
        let name = format_ident!("{name}");
        let number = Literal::i32_unsuffixed(constant.number);
        let key = format!(" `{}` in `instances.lock`.", constant.key);
        let provisional = constant.provisional.then(|| {
            quote! {
                #[doc = ""]
                #[doc = " Provisional: no entry of `instances.lock` holds this number yet, and `ridl lock` writes it."]
            }
        });
        items.push(quote! {
            #[doc = #key]
            #provisional
            pub const #name: i32 = #number;
        });
    }
    for marker in node.markers.values() {
        items.push(marker.items.clone());
    }
    for (segment, child) in &node.children {
        let module = ident(segment);
        let inner = items_of(child, segment);
        if inner.is_empty() {
            continue;
        }
        let inception = (segment == parent).then(|| quote! { #[allow(clippy::module_inception)] });
        items.push(quote! {
            #inception
            pub mod #module {
                #(#inner)*
            }
        });
    }
    items
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::generate_pipeline;

    /// One component: its package, its name and its `(instance, number,
    /// provisional)` entries.
    type Spec<'a> = (&'a str, &'a str, &'a [(&'a str, i32, bool)]);

    fn system_of(components: &[Spec<'_>]) -> v2::System {
        v2::System {
            components: components
                .iter()
                .map(|(package, name, numbers)| v2::Component {
                    package: package.to_string(),
                    name: name.to_string(),
                    numbers: numbers
                        .iter()
                        .map(|(instance, number, provisional)| v2::InstanceNumber {
                            instance: instance.to_string(),
                            number: *number,
                            provisional: *provisional,
                        })
                        .collect(),
                    ..Default::default()
                })
                .collect(),
            ..Default::default()
        }
    }

    #[test]
    fn every_instance_is_a_constant_under_its_component_path() {
        let source = generate_instances_module(&system_of(&[
            (
                "veh.adas",
                "Cruise",
                &[("primary", 1, false), ("backup", 2, false)],
            ),
            ("", "veh.ego.Status", &[("Unit", 3, true)]),
        ]))
        .unwrap()
        .rust_source;
        assert!(source.contains("pub mod adas"), "{source}");
        assert!(source.contains("pub mod cruise"), "{source}");
        assert!(source.contains("pub const PRIMARY: i32 = 1;"), "{source}");
        assert!(source.contains("pub const BACKUP: i32 = 2;"), "{source}");
        assert!(source.contains("pub mod status"), "{source}");
        assert!(source.contains("pub const UNIT: i32 = 3;"), "{source}");
        assert!(
            source.contains("/// `veh.adas.Cruise/primary` in `instances.lock`."),
            "{source}"
        );
        assert_eq!(source.matches("Provisional:").count(), 1, "{source}");
    }

    /// A component named like the last segment of its package gives a module
    /// inside a module of the same name, which clippy's `module_inception`
    /// lint refuses under `-D warnings` unless it is allowed there.
    #[test]
    fn a_module_named_like_its_parent_allows_module_inception() {
        let source = generate_instances_module(&system_of(&[
            ("veh.adas", "Adas", &[("Unit", 1, false)]),
            ("veh.adas", "Cruise", &[("Unit", 2, false)]),
        ]))
        .unwrap()
        .rust_source;
        let allow = "#[allow(clippy::module_inception)]";
        assert_eq!(source.matches(allow).count(), 1, "{source}");
        let at = source.find(allow).unwrap();
        assert!(
            source[at + allow.len()..]
                .trim_start()
                .starts_with("pub mod adas {"),
            "{source}"
        );
        assert!(
            source[..at].trim_end().ends_with("pub mod adas {"),
            "{source}"
        );
    }

    /// A segment of the qualified name that is a Rust keyword names a module
    /// the way a package segment does: a raw identifier, or a trailing
    /// underscore for the words a raw identifier cannot spell.
    #[test]
    fn a_keyword_segment_is_escaped_in_the_module_path() {
        let source = generate_instances_module(&system_of(&[
            ("veh.match", "Cruise", &[("Unit", 1, false)]),
            ("veh.self", "Cruise", &[("Unit", 2, false)]),
        ]))
        .unwrap()
        .rust_source;
        assert!(source.contains("pub mod r#match {"), "{source}");
        assert!(source.contains("pub mod self_ {"), "{source}");
        syn::parse_file(&source).expect("the module parses as Rust");
    }

    // The attach part: one marker type per component.

    /// The package every attach test uses: two declared interfaces, a service
    /// that lists both, an inline service, and an interface and an inline
    /// service the descriptors refuse (their parameter is an unbounded
    /// string).
    const ATTACH_SOURCE: &str = "package veh.cabin\n\
        type Level : integer [0..100]\n\
        interface Cabin {\n  signal level: Level @10ms\n}\n\
        interface Horn {\n  signal active: Level @10ms\n}\n\
        interface Pump {\n  command push(text: string) @[..50ms]\n}\n\
        service Control: Cabin, Horn\n\
        service Solo {\n  signal flow: Level @10ms\n}\n\
        service Leak {\n  command push(text: string) @[..50ms]\n}\n";

    const FLATBUFFERS: &[crate::WireEncoding] = &[crate::WireEncoding::FlatBuffers];

    /// `source` with no whitespace and no trailing comma before `>`, which the
    /// formatter inserts when it breaks a turbofish across lines.
    fn flat(source: &str) -> String {
        source
            .split_whitespace()
            .collect::<String>()
            .replace(",>", ">")
    }

    fn attach_package() -> v2::Package {
        ridlc::compile("veh.cabin.ridl", ATTACH_SOURCE).package
    }

    fn entry(name: &str, number: u32, inline: bool, service: &str) -> v2::RegionInterface {
        v2::RegionInterface {
            name: name.to_string(),
            number,
            inline,
            service: service.to_string(),
            ..Default::default()
        }
    }

    fn cabin_region() -> v2::Region {
        v2::Region {
            catalog: "veh.cabin".to_string(),
            interfaces: vec![
                entry("Cabin", 1, false, "veh.cabin.Control"),
                entry("Horn", 2, false, "veh.cabin.Control"),
                entry("Pump", 3, false, "veh.cabin.Pumping"),
                entry("veh.cabin.Solo", 4, true, "veh.cabin.Solo"),
                entry("veh.cabin.Leak", 5, true, "veh.cabin.Leak"),
            ],
            ..Default::default()
        }
    }

    fn requires(name: &str, inline: bool) -> v2::Require {
        v2::Require {
            interface: Some(v2::InterfaceRef {
                catalog: "veh.cabin".to_string(),
                name: name.to_string(),
                inline,
            }),
            ..Default::default()
        }
    }

    fn component(
        package: &str,
        name: &str,
        offers: &[&str],
        requires: Vec<v2::Require>,
    ) -> v2::Component {
        v2::Component {
            package: package.to_string(),
            name: name.to_string(),
            offers: offers
                .iter()
                .map(|service| v2::Offer {
                    service: service.to_string(),
                    ..Default::default()
                })
                .collect(),
            requires,
            ..Default::default()
        }
    }

    fn attach_system(components: Vec<v2::Component>) -> v2::System {
        v2::System {
            regions: vec![cabin_region()],
            components,
            ..Default::default()
        }
    }

    fn cabin_catalogs() -> BTreeMap<String, Vec<u8>> {
        BTreeMap::from([("veh.cabin".to_string(), vec![1, 2, 3])])
    }

    /// The attach part of `system` over the cabin package, FlatBuffers only.
    fn attached(
        system: &v2::System,
        catalogs: &BTreeMap<String, Vec<u8>>,
    ) -> Result<InstancesModule, GenerateError> {
        let package = attach_package();
        let packages = [&package];
        generate_instances_module_with(
            system,
            &AttachInputs {
                packages: &packages,
                catalogs,
                encodings: FLATBUFFERS,
            },
        )
    }

    #[test]
    fn a_component_gets_a_marker_type_with_its_table() {
        let system = attach_system(vec![
            component("veh.cabin", "Climate", &["veh.cabin.Control"], vec![]),
            component(
                "veh.cabin",
                "Panel",
                &[],
                vec![requires("Cabin", false), requires("Horn", false)],
            ),
        ]);
        let module = attached(&system, &cabin_catalogs()).unwrap();
        let source = module.generated.rust_source;
        assert!(module.unattachable.is_empty());
        assert!(source.contains("pub struct Panel;"), "{source}");
        assert!(source.contains("pub struct Climate;"), "{source}");
        assert!(
            source.contains("impl ::ridl_rt::attach::Component for Panel"),
            "{source}"
        );
        assert_eq!(source.matches("CatalogUse::new(").count(), 2, "{source}");
        assert_eq!(source.matches("Role::Required").count(), 2, "{source}");
        assert_eq!(source.matches("Role::Provided").count(), 2, "{source}");
        assert!(
            flat(&source).contains(
                "InterfaceUse::of::<crate::veh::cabin::Cabin>(::ridl_rt::attach::Role::Required)"
            ),
            "{source}"
        );
        assert!(
            source
                .contains("<crate::veh::cabin::Cabin as ::ridl_rt::contract::Interface>::CATALOG"),
            "{source}"
        );
        assert!(
            source.contains("crate::instances::__CATALOG_VEH_CABIN"),
            "{source}"
        );
        syn::parse_file(&source).expect("the module parses as Rust");
    }

    /// The cabin package with an interface `Screen` of number 3 that nests
    /// `slots : [Widget; 2]` under the numbers 7 and 2 (the lock gave index 1
    /// the lower number), and the cabin region with `Screen` listed by the
    /// service `veh.cabin.Showing`.
    fn nested_package_and_system(components: Vec<v2::Component>) -> (v2::Package, v2::System) {
        let source = format!(
            "{ATTACH_SOURCE}interface Widget {{\n  signal level: Level @10ms\n}}\n\
             interface Screen {{\n  signal level: Level @10ms\n  slots : [Widget; 2]\n}}\n\
             service Showing: Screen\n"
        );
        let mut package = ridlc::compile("veh.cabin.ridl", &source).package;
        // Numbers no other interface of the package holds.
        let mut free = 100;
        for interface in &mut package.interfaces {
            match interface.name.as_str() {
                "Screen" => interface.number = 3,
                _ => {
                    interface.number = free;
                    free += 1;
                }
            }
        }
        let screen = package
            .interfaces
            .iter_mut()
            .find(|interface| interface.name == "Screen")
            .unwrap();
        let Some(v2::decl::Kind::NestedMember(slots)) = &mut screen.interactions[1].kind else {
            panic!("the second member of Screen is the nested member");
        };
        slots.instances[0].number = 7;
        slots.instances[1].number = 2;
        let mut system = attach_system(components);
        system.regions[0]
            .interfaces
            .push(entry("Screen", 3, false, "veh.cabin.Showing"));
        (package, system)
    }

    #[test]
    fn a_component_lists_each_instance_in_number_order() {
        let (package, system) = nested_package_and_system(vec![component(
            "veh.cabin",
            "Display",
            &["veh.cabin.Showing"],
            vec![],
        )]);
        let packages = [&package];
        let module = generate_instances_module_with(
            &system,
            &AttachInputs {
                packages: &packages,
                catalogs: &cabin_catalogs(),
                encodings: FLATBUFFERS,
            },
        )
        .unwrap();
        assert!(module.unattachable.is_empty(), "{:?}", module.unattachable);
        // The formatter puts a comma after the last argument of a call it breaks.
        let source = flat(&module.generated.rust_source).replace(",)", ")");
        let outer = source
            .find(
                "InterfaceUse::of::<crate::veh::cabin::Screen>(::ridl_rt::attach::Role::Provided)",
            )
            .expect(&source);
        let instance = |k: usize| {
            source
                .find(&format!(
                    "InterfaceUse::instance::<crate::veh::cabin::Screen>(&<crate::veh::cabin::Screen\
                     as::ridl_rt::contract::Interface>::NESTED[{k}],::ridl_rt::attach::Role::Provided)"
                ))
                .expect(&source)
        };
        // NESTED[0] is number 2, the outer row is 3, NESTED[1] is 7.
        assert!(instance(0) < outer, "{source}");
        assert!(outer < instance(1), "{source}");
        assert_eq!(source.matches("InterfaceUse::instance::<").count(), 2);
        assert_eq!(
            source
                .matches("impl::ridl_rt::attach::Provides<crate::veh::cabin::Screen>")
                .count(),
            1,
            "{source}"
        );
        assert_eq!(
            source.matches("impl::ridl_rt::attach::Provides<").count(),
            1
        );
        syn::parse_file(&module.generated.rust_source).expect("the module parses as Rust");
    }

    #[test]
    fn a_required_nested_interface_lists_its_instances_with_the_role_required() {
        let (package, system) = nested_package_and_system(vec![component(
            "veh.cabin",
            "Viewer",
            &[],
            vec![requires("Screen", false)],
        )]);
        let packages = [&package];
        let module = generate_instances_module_with(
            &system,
            &AttachInputs {
                packages: &packages,
                catalogs: &cabin_catalogs(),
                encodings: FLATBUFFERS,
            },
        )
        .unwrap();
        // The formatter puts a comma after the last argument of a call it breaks.
        let source = flat(&module.generated.rust_source).replace(",)", ")");
        assert_eq!(
            source
                .matches("NESTED[0],::ridl_rt::attach::Role::Required)")
                .count(),
            1,
            "{source}"
        );
        assert_eq!(
            source
                .matches("NESTED[1],::ridl_rt::attach::Role::Required)")
                .count(),
            1,
            "{source}"
        );
        assert_eq!(
            source.matches("impl::ridl_rt::attach::Requires<").count(),
            1
        );
    }

    #[test]
    fn an_offered_and_required_interface_has_the_role_both() {
        let system = attach_system(vec![component(
            "veh.cabin",
            "Relay",
            &["veh.cabin.Control"],
            vec![requires("Cabin", false)],
        )]);
        let source = attached(&system, &cabin_catalogs())
            .unwrap()
            .generated
            .rust_source;
        assert_eq!(source.matches("Role::Both").count(), 1, "{source}");
        assert_eq!(source.matches("Role::Provided").count(), 1, "{source}");
        assert_eq!(source.matches("Role::Required").count(), 0, "{source}");
        assert!(
            flat(&source).contains(
                "InterfaceUse::of::<crate::veh::cabin::Cabin>(::ridl_rt::attach::Role::Both)"
            ),
            "{source}"
        );
    }

    #[test]
    fn a_marker_implements_requires_for_each_required_interface() {
        let system = attach_system(vec![component(
            "veh.cabin",
            "Panel",
            &[],
            vec![requires("Cabin", false), requires("Horn", false)],
        )]);
        let source = attached(&system, &cabin_catalogs())
            .unwrap()
            .generated
            .rust_source;
        let flat = flat(&source);
        assert!(
            flat.contains("impl::ridl_rt::attach::Requires<crate::veh::cabin::Cabin>forPanel{}"),
            "{source}"
        );
        assert!(
            flat.contains("impl::ridl_rt::attach::Requires<crate::veh::cabin::Horn>forPanel{}"),
            "{source}"
        );
        assert_eq!(flat.matches("attach::Provides<").count(), 0, "{source}");
    }

    #[test]
    fn a_marker_implements_provides_for_each_provided_interface() {
        let system = attach_system(vec![component(
            "veh.cabin",
            "Climate",
            &["veh.cabin.Control"],
            vec![],
        )]);
        let source = attached(&system, &cabin_catalogs())
            .unwrap()
            .generated
            .rust_source;
        let flat = flat(&source);
        assert!(
            flat.contains("impl::ridl_rt::attach::Provides<crate::veh::cabin::Cabin>forClimate{}"),
            "{source}"
        );
        assert!(
            flat.contains("impl::ridl_rt::attach::Provides<crate::veh::cabin::Horn>forClimate{}"),
            "the second interface of the provided service: {source}"
        );
        assert_eq!(flat.matches("attach::Provides<").count(), 2, "{source}");
        assert_eq!(flat.matches("attach::Requires<").count(), 0, "{source}");
    }

    #[test]
    fn an_interface_with_the_role_both_gets_both_impls() {
        let system = attach_system(vec![component(
            "veh.cabin",
            "Relay",
            &["veh.cabin.Control"],
            vec![requires("Cabin", false)],
        )]);
        let source = attached(&system, &cabin_catalogs())
            .unwrap()
            .generated
            .rust_source;
        let flat = flat(&source);
        assert!(
            flat.contains("impl::ridl_rt::attach::Requires<crate::veh::cabin::Cabin>forRelay{}"),
            "{source}"
        );
        assert!(
            flat.contains("impl::ridl_rt::attach::Provides<crate::veh::cabin::Cabin>forRelay{}"),
            "{source}"
        );
        // The marker gets no impl beyond its roles: it requires Cabin only,
        // so it has no Requires impl for Horn, which it only provides.
        assert!(
            flat.contains("impl::ridl_rt::attach::Provides<crate::veh::cabin::Horn>forRelay{}"),
            "{source}"
        );
        assert_eq!(flat.matches("attach::Requires<").count(), 1, "{source}");
        assert_eq!(flat.matches("attach::Provides<").count(), 2, "{source}");
        assert!(
            !flat.contains("attach::Requires<crate::veh::cabin::Horn>"),
            "{source}"
        );
    }

    /// An inline service has a descriptor named by the service's declared
    /// name, so a component that provides or requires one gets its table.
    #[test]
    fn a_component_using_an_inline_service_gets_its_table() {
        let system = attach_system(vec![
            component(
                "veh.cabin",
                "Panel",
                &[],
                vec![requires("veh.cabin.Solo", true)],
            ),
            component("veh.cabin", "Pipe", &["veh.cabin.Solo"], vec![]),
        ]);
        let module = attached(&system, &cabin_catalogs()).unwrap();
        let source = module.generated.rust_source;
        assert!(module.unattachable.is_empty(), "{:?}", module.unattachable);
        assert!(source.contains("pub struct Panel;"), "{source}");
        assert!(source.contains("pub struct Pipe;"), "{source}");
        assert!(
            flat(&source).contains(
                "InterfaceUse::of::<crate::veh::cabin::Solo>(::ridl_rt::attach::Role::Required)"
            ),
            "{source}"
        );
        assert!(
            flat(&source).contains(
                "InterfaceUse::of::<crate::veh::cabin::Solo>(::ridl_rt::attach::Role::Provided)"
            ),
            "{source}"
        );
        syn::parse_file(&source).expect("the module parses as Rust");
    }

    /// The face of `Leak` cannot be carried, so the pipeline leaves the marker
    /// note and no descriptor. The component that uses it gets no table and is
    /// reported; a component of the same system that uses only typed
    /// interfaces still gets one.
    #[test]
    fn a_component_using_an_inline_service_without_a_face_is_reported_and_skipped() {
        let package = attach_package();
        let pipeline = generate_pipeline(&package, FLATBUFFERS, false, &[])
            .unwrap()
            .rust_source;
        assert!(pipeline.contains("__RIDL_NO_FACE_Leak"), "{pipeline}");
        assert!(
            pipeline.contains("impl ::ridl_rt::contract::Interface for Solo"),
            "{pipeline}"
        );
        let system = attach_system(vec![
            component(
                "veh.cabin",
                "Panel",
                &[],
                vec![
                    requires("veh.cabin.Solo", true),
                    requires("veh.cabin.Leak", true),
                ],
            ),
            component(
                "veh.cabin",
                "Gauge",
                &[],
                vec![requires("veh.cabin.Solo", true)],
            ),
        ]);
        let module = attached(&system, &cabin_catalogs()).unwrap();
        let source = module.generated.rust_source;
        assert!(!source.contains("pub struct Panel;"), "{source}");
        assert!(source.contains("pub struct Gauge;"), "{source}");
        assert_eq!(module.unattachable.len(), 1);
        assert_eq!(module.unattachable[0].component, "veh.cabin.Panel");
        assert_eq!(module.unattachable[0].interface, "veh.cabin.Leak");
    }

    /// A declared interface and an inline service of one unit can have one
    /// catalog name: the declared interface `Solo` of package `u.u.v` is
    /// `u.v.Solo` below the unit `u`, and the global name of the inline service
    /// `Solo` of package `u.v` is `u.v.Solo`. The inline flag of the key
    /// selects the shape, whichever package comes first.
    #[test]
    fn a_declared_interface_and_an_inline_service_with_one_catalog_name_are_told_apart() {
        let mut inline = ridlc::compile(
            "inline.ridl",
            "package u.v
type Level : integer [0..100]
             service Solo {
  signal flow: Level @10ms
}
",
        )
        .package;
        let mut declared = ridlc::compile(
            "declared.ridl",
            "package u.u.v
type Level : integer [0..100]
             interface Solo {
  signal flow: Level @10ms
}
",
        )
        .package;
        inline.unit = "u".to_string();
        declared.unit = "u".to_string();
        for packages in [[&inline, &declared], [&declared, &inline]] {
            let mut paths = TypedPaths::new(&packages, FLATBUFFERS);
            let key = |inline: bool| v1::InterfaceKey {
                catalog: "u".to_string(),
                number: 1,
                name: "u.v.Solo".to_string(),
                inline,
            };
            assert_eq!(
                flat(&paths.path_of(&key(false)).expect("declared").to_string()),
                "crate::u::u::v::Solo"
            );
            assert_eq!(
                flat(&paths.path_of(&key(true)).expect("inline").to_string()),
                "crate::u::v::Solo"
            );
        }
    }

    #[test]
    fn a_component_without_interfaces_has_no_marker_type() {
        let system = attach_system(vec![component("veh.cabin", "Idle", &[], vec![])]);
        let module = attached(&system, &BTreeMap::new()).unwrap();
        assert!(!module.generated.rust_source.contains("pub struct"));
        assert!(module.unattachable.is_empty());
    }

    #[test]
    fn a_component_with_an_untyped_interface_is_reported_and_skipped() {
        // The backend skips `Pump`: the pipeline leaves the marker note and
        // no descriptor, which is what the table must not name.
        let package = attach_package();
        let pipeline = generate_pipeline(&package, FLATBUFFERS, false, &[])
            .unwrap()
            .rust_source;
        assert!(pipeline.contains("__RIDL_NO_FACE_Pump"), "{pipeline}");
        assert!(
            pipeline.contains("impl ::ridl_rt::contract::Interface for Cabin"),
            "{pipeline}"
        );
        let system = attach_system(vec![component(
            "veh.cabin",
            "Panel",
            &[],
            vec![requires("Cabin", false), requires("Pump", false)],
        )]);
        let module = attached(&system, &cabin_catalogs()).unwrap();
        assert!(!module.generated.rust_source.contains("pub struct"));
        assert_eq!(module.unattachable.len(), 1);
        assert_eq!(module.unattachable[0].component, "veh.cabin.Panel");
        assert_eq!(module.unattachable[0].interface, "Pump");
    }

    #[test]
    fn the_unattachable_set_needs_no_catalog_bytes_and_matches_the_module() {
        let system = attach_system(vec![
            component("veh.cabin", "Panel", &[], vec![requires("Pump", false)]),
            component("veh.cabin", "Gauge", &[], vec![requires("Cabin", false)]),
        ]);
        let package = attach_package();
        let packages = [&package];
        let listed = unattachable_components(&system, &packages, FLATBUFFERS);
        assert_eq!(listed.len(), 1);
        assert_eq!(listed[0].component, "veh.cabin.Panel");
        assert_eq!(
            listed,
            attached(&system, &cabin_catalogs()).unwrap().unattachable
        );
        assert!(unattachable_components(&system, &packages, &[]).is_empty());
    }

    #[test]
    fn an_interface_that_nests_a_skipped_interface_is_not_attachable() {
        // `Dash` has no reason of its own to be skipped, but it nests `Pump`,
        // which the pipeline skips, so the pipeline refuses `Dash` and the
        // table must not name it.
        let source = format!(
            "{ATTACH_SOURCE}interface Dash {{\n  signal level: Level @10ms\n  pumps : [Pump; 2]\n}}\n"
        );
        let package = ridlc::compile("veh.cabin.ridl", &source).package;
        let packages = [&package];
        let mut system = attach_system(vec![
            component("veh.cabin", "Panel", &[], vec![requires("Dash", false)]),
            component("veh.cabin", "Gauge", &[], vec![requires("Cabin", false)]),
        ]);
        system.regions[0]
            .interfaces
            .push(entry("Dash", 6, false, "veh.cabin.Dashing"));
        let listed = unattachable_components(&system, &packages, FLATBUFFERS);
        assert_eq!(listed.len(), 1, "{listed:?}");
        assert_eq!(listed[0].component, "veh.cabin.Panel");
        assert_eq!(listed[0].interface, "Dash");
    }

    #[test]
    fn without_encodings_no_component_is_reported() {
        let system = attach_system(vec![component(
            "veh.cabin",
            "Panel",
            &[],
            vec![requires("Cabin", false)],
        )]);
        let package = attach_package();
        let packages = [&package];
        let module = generate_instances_module_with(
            &system,
            &AttachInputs {
                packages: &packages,
                catalogs: &cabin_catalogs(),
                encodings: &[],
            },
        )
        .unwrap();
        assert!(!module.generated.rust_source.contains("pub struct"));
        assert!(module.unattachable.is_empty());
    }

    #[test]
    fn a_catalog_without_descriptor_bytes_is_refused() {
        let system = attach_system(vec![component(
            "veh.cabin",
            "Panel",
            &[],
            vec![requires("Cabin", false)],
        )]);
        let error = attached(&system, &BTreeMap::new()).err().unwrap();
        assert!(error.message.contains("veh.cabin"), "{}", error.message);
    }

    #[test]
    fn the_descriptor_bytes_are_embedded_once_per_catalog() {
        let system = attach_system(vec![
            component("veh.cabin", "Climate", &["veh.cabin.Control"], vec![]),
            component("veh.cabin", "Panel", &[], vec![requires("Cabin", false)]),
        ]);
        let source = attached(&system, &cabin_catalogs())
            .unwrap()
            .generated
            .rust_source;
        assert_eq!(
            source.matches("pub const __CATALOG_VEH_CABIN").count(),
            1,
            "{source}"
        );
        assert!(source.contains("#[doc(hidden)]"), "{source}");
        assert!(
            flat(&source).contains("__CATALOG_VEH_CABIN:&[u8]=&[1,2,3]"),
            "{source}"
        );
    }

    #[test]
    fn two_markers_with_one_path_are_refused() {
        let system = attach_system(vec![
            component("veh.cabin", "LaneKeep", &[], vec![requires("Cabin", false)]),
            component(
                "veh.cabin",
                "lane_keep",
                &[],
                vec![requires("Cabin", false)],
            ),
        ]);
        let error = attached(&system, &cabin_catalogs()).err().unwrap();
        assert!(
            error.message.contains("veh.cabin.LaneKeep")
                && error.message.contains("veh.cabin.lane_keep"),
            "{}",
            error.message
        );
    }

    /// Pascal case and screaming snake case coincide for a one-letter name, so
    /// the marker type of component `A` and the constant of its instance `a`
    /// would be one name in one module.
    #[test]
    fn a_marker_with_the_name_of_an_instance_constant_is_refused() {
        let mut one_letter = component("veh.cabin", "A", &[], vec![requires("Cabin", false)]);
        one_letter.numbers = vec![v2::InstanceNumber {
            instance: "a".to_string(),
            number: 1,
            provisional: false,
        }];
        let error = attached(&attach_system(vec![one_letter]), &cabin_catalogs())
            .err()
            .unwrap();
        assert!(
            error.message.contains("veh.cabin.A") && error.message.contains("veh.cabin.A/a"),
            "{}",
            error.message
        );
    }

    /// A second package whose interface lives in a second catalog.
    fn second_package() -> v2::Package {
        ridlc::compile(
            "veh.horn.ridl",
            "package veh.horn\n\
             type Level : integer [0..100]\n\
             interface Horn {\n  signal active: Level @10ms\n}\n",
        )
        .package
    }

    /// A third package whose unit name differs from `veh.horn` only in a
    /// character that the constant name maps to the same underscore.
    fn underscored_package() -> v2::Package {
        ridlc::compile(
            "veh_horn.ridl",
            "package veh_horn\n\
             type Level : integer [0..100]\n\
             interface Horn {\n  signal active: Level @10ms\n}\n",
        )
        .package
    }

    fn two_catalog_system() -> v2::System {
        let mut system = attach_system(vec![component(
            "veh.cabin",
            "Panel",
            &[],
            vec![
                requires("Cabin", false),
                v2::Require {
                    interface: Some(v2::InterfaceRef {
                        catalog: "veh.horn".to_string(),
                        name: "Horn".to_string(),
                        inline: false,
                    }),
                    ..Default::default()
                },
            ],
        )]);
        system.regions.push(v2::Region {
            catalog: "veh.horn".to_string(),
            interfaces: vec![entry("Horn", 1, false, "veh.horn.Sounding")],
            ..Default::default()
        });
        system
    }

    fn attached_over_two_catalogs(
        catalogs: &BTreeMap<String, Vec<u8>>,
    ) -> Result<InstancesModule, GenerateError> {
        let (cabin, horn) = (attach_package(), second_package());
        let packages = [&cabin, &horn];
        generate_instances_module_with(
            &two_catalog_system(),
            &AttachInputs {
                packages: &packages,
                catalogs,
                encodings: FLATBUFFERS,
            },
        )
    }

    #[test]
    fn each_catalog_use_names_the_constant_of_its_own_catalog() {
        let catalogs = BTreeMap::from([
            ("veh.cabin".to_string(), vec![1, 2, 3]),
            ("veh.horn".to_string(), vec![7, 8]),
        ]);
        let module = attached_over_two_catalogs(&catalogs).unwrap();
        assert!(module.unattachable.is_empty());
        let source = flat(&module.generated.rust_source);
        assert!(
            source.contains("__CATALOG_VEH_CABIN:&[u8]=&[1,2,3]"),
            "{source}"
        );
        assert!(
            source.contains("__CATALOG_VEH_HORN:&[u8]=&[7,8]"),
            "{source}"
        );
        assert!(
            source.contains(
                "CatalogUse::new(<crate::veh::cabin::Cabinas::ridl_rt::contract::Interface>::CATALOG,\
                 crate::instances::__CATALOG_VEH_CABIN,"
            ),
            "{source}"
        );
        assert!(
            source.contains(
                "CatalogUse::new(<crate::veh::horn::Hornas::ridl_rt::contract::Interface>::CATALOG,\
                 crate::instances::__CATALOG_VEH_HORN,"
            ),
            "{source}"
        );
    }

    #[test]
    fn two_catalogs_with_one_constant_name_are_refused() {
        // `veh.horn` and `veh_horn` both map to `__CATALOG_VEH_HORN`.
        let mut system = two_catalog_system();
        system.regions.push(v2::Region {
            catalog: "veh_horn".to_string(),
            interfaces: vec![entry("Horn", 1, false, "veh_horn.Sounding")],
            ..Default::default()
        });
        system.components.push(component(
            "veh.cabin",
            "Lamp",
            &[],
            vec![v2::Require {
                interface: Some(v2::InterfaceRef {
                    catalog: "veh_horn".to_string(),
                    name: "Horn".to_string(),
                    inline: false,
                }),
                ..Default::default()
            }],
        ));
        let (cabin, horn, underscored) =
            (attach_package(), second_package(), underscored_package());
        let packages = [&cabin, &horn, &underscored];
        let catalogs = BTreeMap::from([
            ("veh.cabin".to_string(), vec![1]),
            ("veh.horn".to_string(), vec![2]),
            ("veh_horn".to_string(), vec![3]),
        ]);
        let error = generate_instances_module_with(
            &system,
            &AttachInputs {
                packages: &packages,
                catalogs: &catalogs,
                encodings: FLATBUFFERS,
            },
        )
        .err()
        .unwrap();
        assert!(
            error.message.contains("`veh.horn`")
                && error.message.contains("`veh_horn`")
                && error.message.contains("__CATALOG_VEH_HORN"),
            "{}",
            error.message
        );
    }

    #[test]
    fn the_table_free_module_is_unchanged() {
        let system = attach_system(vec![component(
            "veh.cabin",
            "Panel",
            &[],
            vec![requires("Cabin", false)],
        )]);
        let source = generate_instances_module(&system).unwrap().rust_source;
        assert!(!source.contains("attach"), "{source}");
    }

    #[test]
    fn two_keys_with_one_constant_path_are_refused() {
        let error = generate_instances_module(&system_of(&[
            ("veh.adas", "LaneKeep", &[("Unit", 1, false)]),
            ("", "veh.adas.lane_keep", &[("Unit", 2, false)]),
        ]))
        .unwrap_err();
        assert!(
            error.message.contains("veh.adas.LaneKeep/Unit"),
            "{}",
            error.message
        );
        assert!(
            error.message.contains("veh.adas.lane_keep/Unit"),
            "{}",
            error.message
        );
    }
}
