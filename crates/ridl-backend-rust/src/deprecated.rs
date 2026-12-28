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
            syn::Item::Struct(item) => {
                let mut used = item.fields.to_token_stream();
                item.generics.to_tokens(&mut used);
                item.generics.where_clause.to_tokens(&mut used);
                used
            }
            syn::Item::Enum(item) => {
                let mut used = item.variants.to_token_stream();
                item.generics.to_tokens(&mut used);
                item.generics.where_clause.to_tokens(&mut used);
                used
            }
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

#[cfg(test)]
mod tests {
    use super::*;
    use quote::quote;

    /// The type `Old` of the package `q.a`, deprecated.
    fn old() -> Deprecated {
        Deprecated {
            local: BTreeSet::from(["Old".to_string()]),
            paths: BTreeSet::from(["q::a::Old".to_string()]),
        }
    }

    /// Whether [`allow_uses`] adds an allow to `item`, or to the item inside
    /// it when it is a module.
    fn allowed(item: TokenStream) -> bool {
        let mut file: syn::File = syn::parse2(item).expect("the item parses");
        allow_uses(&old(), &mut file.items);
        file.to_token_stream()
            .to_string()
            .contains("allow (deprecated)")
    }

    #[test]
    fn every_part_of_an_item_that_can_name_a_type_is_read() {
        for item in [
            quote! { struct Serve<H> where super::Old: Payload<H> { h: H } },
            quote! { struct Serve<H: Stream<Old>> { h: H } },
            quote! { enum Choice<H> where Old: Payload<H> { A(H) } },
            quote! { enum Choice { A(Old) } },
            quote! { impl<H> Serve<H> where Old: Payload<H> {} },
            quote! { fn f<H>() where Old: Payload<H> {} },
            quote! { static S: Option<Old> = None; },
            quote! { type Alias = Old; },
            quote! { pub use crate::q::a::Old; },
            quote! { trait T { fn f() -> Old; } },
            quote! { mod m { type Alias = super::Old; } },
        ] {
            assert!(allowed(item.clone()), "{item}");
        }
    }

    #[test]
    fn a_path_through_the_hidden_module_names_the_type_of_its_package() {
        assert!(allowed(
            quote! { type Alias = crate::q::a::__ridl_package::Old; }
        ));
        assert!(!allowed(
            quote! { type Alias = crate::q::b::__ridl_package::Old; }
        ));
    }

    #[test]
    fn the_definition_of_a_type_does_not_use_its_own_name() {
        assert!(!allowed(quote! { struct Old(i64); }));
        assert!(!allowed(quote! { enum Old { A } }));
    }
}
