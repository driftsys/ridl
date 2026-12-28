//! `#[allow(deprecated)]` on each generated item that names a deprecated
//! declaration, so that the code the generator writes draws no `deprecated`
//! warning of its own. A consumer's own use of the type still draws it.

use proc_macro2::{TokenStream, TokenTree};
use quote::ToTokens;
use ridl_ir::codegen::v1;
use std::collections::BTreeSet;

/// The types that a model marks `@deprecated`, its own declarations and those
/// it reaches in another package, as the generated code of the model's package
/// names them.
#[derive(Default)]
pub(crate) struct Deprecated {
    /// The names of the package's own types, which its code writes bare.
    local: BTreeSet<String>,
    /// The path below `crate` of every one of them, such as `veh::cabin::Level`.
    paths: BTreeSet<String>,
}

/// The deprecated types of `model`.
pub(crate) fn of(model: &v1::Model) -> Deprecated {
    let own = model
        .scope
        .as_ref()
        .map_or("", |scope| scope.package.as_str());
    let local = model.declarations.iter().map(|decl| (own, true, decl));
    let foreign = model.foreign.iter().filter_map(|foreign| {
        let decl = foreign.declaration.as_ref()?;
        Some((foreign.package.as_str(), false, decl))
    });
    let mut out = Deprecated::default();
    for (package, is_local, decl) in local.chain(foreign) {
        if decl.deprecated.is_none() {
            continue;
        }
        let name = crate::ident(crate::declared(decl.name.as_ref())).to_string();
        let mut path: Vec<String> = package
            .split('.')
            .filter(|segment| !segment.is_empty())
            .map(|segment| crate::ident(segment).to_string())
            .collect();
        path.push(name.clone());
        out.paths.insert(path.join("::"));
        if is_local {
            out.local.insert(name);
        }
    }
    out
}

/// Adds the allow to each item of `items`, at every module depth, that names
/// a type of `deprecated`. An item that names none is left as it is.
pub(crate) fn allow_uses(deprecated: &Deprecated, items: &mut [syn::Item]) {
    if !deprecated.paths.is_empty() {
        walk(deprecated, items);
    }
}

fn walk(deprecated: &Deprecated, items: &mut [syn::Item]) {
    for item in items {
        // The definition of a type does not use its own name, so only what
        // it holds is read.
        let used = match item {
            syn::Item::Mod(module) => {
                if let Some((_, items)) = module.content.as_mut() {
                    walk(deprecated, items);
                }
                continue;
            }
            syn::Item::Struct(item) => item.fields.to_token_stream(),
            syn::Item::Enum(item) => item.variants.to_token_stream(),
            _ => item.to_token_stream(),
        };
        if !mentions(deprecated, used) {
            continue;
        }
        let attrs = match item {
            syn::Item::Struct(item) => &mut item.attrs,
            syn::Item::Enum(item) => &mut item.attrs,
            syn::Item::Impl(item) => &mut item.attrs,
            syn::Item::Fn(item) => &mut item.attrs,
            syn::Item::Const(item) => &mut item.attrs,
            syn::Item::Static(item) => &mut item.attrs,
            syn::Item::Trait(item) => &mut item.attrs,
            syn::Item::Type(item) => &mut item.attrs,
            syn::Item::Use(item) => &mut item.attrs,
            _ => continue,
        };
        let allowed = attrs.iter().any(|attr| {
            attr.path().is_ident("allow")
                && attr.meta.require_list().is_ok_and(|list| {
                    list.tokens
                        .clone()
                        .into_iter()
                        .any(|tree| matches!(tree, TokenTree::Ident(lint) if lint == "deprecated"))
                })
        });
        if !allowed {
            attrs.push(syn::parse_quote! { #[allow(deprecated)] });
        }
    }
}

/// Whether `tokens`, at any depth, names a type of `deprecated`: a path from
/// `crate` by the whole path of the type, the package included, and any other
/// identifier by the name of a type of the package itself. So a type of one
/// package is not taken for the type of the same name of another.
fn mentions(deprecated: &Deprecated, tokens: TokenStream) -> bool {
    let trees: Vec<TokenTree> = tokens.into_iter().collect();
    let mut at = 0;
    while at < trees.len() {
        let found = match &trees[at] {
            TokenTree::Ident(ident) if ident == "crate" => {
                let mut path = String::new();
                let mut found = false;
                // Each `::segment` that follows; a type can be followed by
                // the name of one of its items.
                while let Some(
                    [
                        TokenTree::Punct(first),
                        TokenTree::Punct(second),
                        TokenTree::Ident(segment),
                    ],
                ) = trees.get(at + 1..at + 4)
                    && first.as_char() == ':'
                    && second.as_char() == ':'
                {
                    at += 3;
                    if segment == "__ridl_package" {
                        continue;
                    }
                    if !path.is_empty() {
                        path.push_str("::");
                    }
                    path.push_str(&segment.to_string());
                    found |= deprecated.paths.contains(&path);
                }
                found
            }
            TokenTree::Ident(ident) => deprecated.local.contains(&ident.to_string()),
            TokenTree::Group(group) => mentions(deprecated, group.stream()),
            TokenTree::Punct(_) | TokenTree::Literal(_) => false,
        };
        if found {
            return true;
        }
        at += 1;
    }
    false
}
