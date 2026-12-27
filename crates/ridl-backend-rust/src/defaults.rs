//! Default-value derivation with the leaf-recursion rule (typl §5.8).
//!
//! An `impl Default` is emitted for a type only when every field it
//! transitively contains is derivable. The front end records
//! `InitValue.derivable` on scalar types and fields, recursively checking
//! composite fields. The model retains that recorded flag as `Init.one_level`.
//! A named reference is checked against the declaration it names, which the
//! model holds for a type of this package and for a type of another package
//! of the build, so both get the same answer (driftsys/ridl#1617). Only for a
//! package that the build does not hold is the recorded flag used instead.
//! The one exception is a tuple that an interaction induces, a `...Params` or a
//! `...Reply` struct, which gets no `Default` when a field has a type of
//! another package itself, or holds one in an array, a map or a nested tuple.
//! A field typed by a struct or union of this package that holds such a type
//! does not stop the impl ([`tuple_default_expr`]).

use crate::{
    Ctx, ScalarBacking, bool_tokens, class_backing, declared, ident, numeric_tokens, pascal_of,
    scalar_ctor, snake_of, tuple_name, type_path,
};
use proc_macro2::TokenStream;
use quote::quote;
use ridl_ir::codegen::v1;

/// The right-hand side of `fn default() -> Self` for a top-level declaration,
/// or `None` when the type is not fully Default-constructible.
pub(crate) fn decl_default_expr(ctx: &Ctx, decl: &v1::Declaration) -> Option<TokenStream> {
    let name = declared(decl.name.as_ref());
    match decl.kind.as_ref() {
        Some(v1::declaration::Kind::Scalar(sc)) => type_def_default(name, decl.init.as_ref()?, sc),
        Some(v1::declaration::Kind::Struct(sd)) => struct_default(ctx, name, sd),
        Some(v1::declaration::Kind::Enum(ed)) => enum_default(name, ed),
        Some(v1::declaration::Kind::EnumSet(_)) => Some(enum_set_default(name)),
        Some(v1::declaration::Kind::Union(ud)) => union_default(ctx, name, ud),
        // A constant emits no value to default, and an interaction rides
        // `Interface.interactions` rather than a package declaration. No
        // Default either way.
        Some(v1::declaration::Kind::Constant(_)) | None => None,
    }
}

/// Reference position: what is known about the slot a value fills. `flag` is
/// the enclosing field's T15 derivability flag — the IR's own one-level
/// `InitValue.derivable`, which the model carries as `Init.one_level`:
/// `Some` for a struct field, `None` for a tuple field or a collection
/// element, which carry no `InitValue`. A tuple in this position names itself
/// through the model, so there is no name hint to carry.
struct Slot<'a> {
    init_value: Option<&'a str>,
    declared_init: Option<&'a str>,
    flag: Option<bool>,
    /// Set inside a tuple that an interaction induces, where a type of
    /// another package gives no value.
    same_package_only: bool,
}

/// A named scalar's own default.
///
/// The model's `Init.derivable` on a scalar declaration is exactly the
/// condition this used to compute — the IR's flag and a constructible init
/// text together (`facts::Inits::type_def`) — so it is read rather than
/// recomputed, and the value it carries is the init text.
fn type_def_default(name: &str, init: &v1::Init, sc: &v1::Scalar) -> Option<TokenStream> {
    if !init.derivable {
        return None;
    }
    let inner = scalar_default_value(class_backing(sc.class), init.value.as_deref())?;
    let name_id = ident(name);
    // A vacuous type has no `new_unchecked`; its `new` is `const` and
    // infallible, so it stands in here (`scalar_ctor`).
    let ctor = scalar_ctor(sc);
    Some(quote! { #name_id::#ctor(#inner) })
}

/// The inner value of a newtype default for a scalar backing. A derivable
/// numeric or unit type carries its init text (`"0"` or `min`). A string type
/// with a declared init emits that init verbatim as a string literal; without a
/// declared init the derivable case admits length 0 and defaults to the empty
/// string (I1). A bytes init carries the UTF-8 bytes of that same literal;
/// the derivable zero-length case defaults to the empty vector.
fn scalar_default_value(backing: ScalarBacking, value: Option<&str>) -> Option<TokenStream> {
    match backing {
        ScalarBacking::Float => Some(numeric_tokens(value?, true)),
        ScalarBacking::Integer => Some(numeric_tokens(value?, false)),
        ScalarBacking::Boolean => Some(bool_tokens(value.unwrap_or("false"))),
        ScalarBacking::String => match value {
            // A path rather than `.to_string()`: `ToString` is not in the
            // prelude of a `no_std` crate, and the generated crate is one
            // with its `std` feature off.
            Some(text) if !text.is_empty() => Some(quote! { ::std::string::String::from(#text) }),
            _ => Some(quote! { ::std::string::String::new() }),
        },
        ScalarBacking::Bytes => match value {
            Some(text) if !text.is_empty() => Some(quote! { #text.as_bytes().to_vec() }),
            _ => Some(quote! { ::std::vec::Vec::new() }),
        },
    }
}

fn struct_default(ctx: &Ctx, name: &str, sd: &v1::Struct) -> Option<TokenStream> {
    let name_id = ident(name);
    let mut inits = Vec::new();
    for slot in &sd.slots {
        if let Some(v1::slot::Occupant::Field(field)) = slot.occupant.as_ref() {
            // The same projection `emit_field` applies, or the initializer
            // names a field the struct does not have (ADR-0016 decision 2).
            let fname = ident(snake_of(field.name.as_ref()));
            let expr = field_default_expr(ctx, field)?;
            inits.push(quote! { #fname: #expr });
        }
    }
    Some(quote! { #name_id { #(#inits),* } })
}

/// The init value of one struct field as an expression of the field's Rust
/// type (typl §5.8), or `None` when the position is not constructible. Read
/// by the struct's `Default` body, and by the podbuf encoder, which writes a
/// deprecated field as its init value.
pub(crate) fn field_default_expr(ctx: &Ctx, field: &v1::Field) -> Option<TokenStream> {
    let ft = field.r#type.as_ref()?;
    let init = field.init.as_ref();
    let slot = Slot {
        init_value: init.and_then(|i| i.value.as_deref()),
        declared_init: field.declared_init.as_deref(),
        flag: Some(init.is_some_and(|i| i.one_level)),
        same_package_only: false,
    };
    slot_default(ctx, ft, &slot)
}

/// The body of `Signal::init()`: the channel init value (ridl §4.4).
///
/// The `= value` written on the signal wins over the init value of the payload
/// type, and is built through the constructor of the type, so the type needs no
/// `Default` impl. A signal without one takes the `Default` of the type, which
/// RIDL-109 guarantees. A payload of a package that the build does not hold has
/// an unknown backing, and takes the `Default` of the type too.
pub(crate) fn signal_init_expr(ctx: &Ctx, signal: &v1::SignalShape) -> TokenStream {
    let reference = signal.payload.as_ref().and_then(|p| p.r#type.as_ref());
    let declared = signal.declared_init.as_deref().and_then(|declared| {
        let slot = Slot {
            init_value: None,
            declared_init: Some(declared),
            flag: None,
            same_package_only: false,
        };
        named_default(ctx, reference?, &slot)
    });
    declared.unwrap_or_else(|| {
        let payload = type_path(crate::descriptors::payload_reference(
            signal.payload.as_ref(),
        ));
        // The trait's path rather than `T::default()`, which an enum set bit
        // named `default` would capture
        // (`docs/technotes/rust-backend-name-collisions.md`, X-16).
        quote! { <#payload as ::core::default::Default>::default() }
    })
}

/// The `Default` body for one generated tuple struct (typl §11). Tuple fields
/// carry no `InitValue`, so the slot has no flag.
///
/// A tuple that an interaction induces, a `...Params` or a `...Reply` struct,
/// gets no `Default` when a field has a type of another package itself, or
/// holds one in an array, a map or a nested tuple. A field typed by a struct
/// or union of this package that holds such a type does not stop the impl.
/// No generated code calls the `Default` of such a tuple, and adding the impl
/// would change the public surface of the generated crate
/// (driftsys/ridl#1382).
pub(crate) fn tuple_default_expr(ctx: &Ctx, tuple: &v1::InducedTuple) -> Option<TokenStream> {
    let name_id = ident(tuple_name(tuple));
    let same_package_only = matches!(
        tuple.origin,
        Some(v1::induced_tuple::Origin::Interaction(_))
    );
    let mut inits = Vec::new();
    for field in &tuple.fields {
        let ft = field.r#type.as_ref()?;
        // The same projection `emit_tuple_struct` applies, or the initializer
        // names a field the tuple struct does not have (ADR-0016 decision 2).
        let fname = ident(snake_of(field.name.as_ref()));
        let slot = Slot {
            init_value: None,
            declared_init: None,
            flag: None,
            same_package_only,
        };
        let expr = slot_default(ctx, ft, &slot)?;
        inits.push(quote! { #fname: #expr });
    }
    Some(quote! { #name_id { #(#inits),* } })
}

/// Every prelude name and every `default()` call is written by path, for the
/// reason `crate::class_tokens` gives and one more: a path call
/// `T::default()` resolves an inherent item first, so an enum set bit named
/// `default` would capture it (`docs/technotes/rust-backend-name-collisions.md`, X-16).
/// `<T as ::core::default::Default>::default()` reaches the trait method.
fn slot_default(ctx: &Ctx, ft: &v1::Type, slot: &Slot) -> Option<TokenStream> {
    if ft.optional {
        if slot.declared_init.is_none() {
            return Some(quote! { ::core::option::Option::None });
        }
        let mut inner = ft.clone();
        inner.optional = false;
        let value = slot_default(ctx, &inner, slot)?;
        return Some(quote! { ::core::option::Option::Some(#value) });
    }
    match ft.kind.as_ref() {
        Some(v1::r#type::Kind::Named(reference)) => named_default(ctx, reference, slot),
        Some(v1::r#type::Kind::Primitive(prim)) => primitive_default(*prim, slot),
        Some(v1::r#type::Kind::Inline(sc)) => {
            if slot.flag == Some(false) {
                None
            } else {
                scalar_default_value(class_backing(sc.class), slot.init_value)
            }
        }
        Some(v1::r#type::Kind::Tuple(reference)) => {
            let tuple = ctx.tuple(reference.index)?;
            if tuple_default_expr(ctx, tuple).is_some() {
                let id = ident(tuple_name(tuple));
                Some(quote! { <#id as ::core::default::Default>::default() })
            } else {
                None
            }
        }
        Some(v1::r#type::Kind::Array(array)) => array_default(ctx, array, slot),
        Some(v1::r#type::Kind::Map(map)) => map_default(ctx, map, slot),
        // A stream is an interaction-position type (ridl §12.3); it never
        // reaches a struct or tuple field in checked IR, and it has no
        // Default either way.
        Some(v1::r#type::Kind::Stream(_)) | None => None,
    }
}

fn named_default(ctx: &Ctx, reference: &v1::TypeRef, slot: &Slot) -> Option<TokenStream> {
    if slot.same_package_only && reference.foreign {
        return None;
    }
    let Some(decl) = ctx.target(reference) else {
        // A type of a package that the build does not hold: its backing is
        // unknown. A declared init on such a field cannot be wrapped without
        // that backing, and the referenced type's own default would be a
        // wrong value, so the containing struct gets no `Default` (I2).
        // Without a declared init, the enclosing field's T15 flag is trusted.
        if reference.foreign && slot.declared_init.is_none() && slot.flag == Some(true) {
            let path = type_path(&reference.reference);
            return Some(quote! { <#path as ::core::default::Default>::default() });
        }
        return None;
    };
    match decl.kind.as_ref() {
        Some(v1::declaration::Kind::Scalar(sc)) => {
            let path = type_path(&reference.reference);
            if let Some(declared) = slot.declared_init {
                let inner = scalar_default_value(class_backing(sc.class), Some(declared))?;
                let ctor = scalar_ctor(sc);
                Some(quote! { #path::#ctor(#inner) })
            } else {
                type_def_default(self::declared(decl.name.as_ref()), decl.init.as_ref()?, sc)?;
                Some(quote! { <#path as ::core::default::Default>::default() })
            }
        }
        Some(v1::declaration::Kind::Enum(ed)) => {
            if let Some(declared) = slot.declared_init {
                // The checker resolves constants and exact integral
                // spellings to canonical integer text. Select by value,
                // which is an enum member's identity (typl §8).
                let value = declared.parse::<i64>().ok()?;
                let chosen = ed.values.iter().find(|member| member.value == value)?;
                let path = type_path(&reference.reference);
                let variant = ident(&pascal_of(chosen.name.as_ref()));
                Some(quote! { #path::#variant })
            } else {
                named_type_default(ctx, reference)
            }
        }
        // A composite or an enum set: recurse rather than trust a one-level
        // flag.
        _ => named_type_default(ctx, reference),
    }
}

fn named_type_default(ctx: &Ctx, reference: &v1::TypeRef) -> Option<TokenStream> {
    let decl = ctx.target(reference)?;
    // Guard the one recursion point into a named declaration's Default. A
    // cyclic composite (`struct S { next: S }`) is TYPL-206 upstream, but the
    // backend must not trust that gate: on a cycle it denies a Default rather
    // than recurse forever and overflow the stack (C1b, defense in depth).
    // The key holds the package, because two packages may spell one name.
    let key = format!("{}.{}", reference.package, declared(decl.name.as_ref()));
    if !ctx.enter_default(&key) {
        return None;
    }
    let derivable = decl_default_expr(ctx, decl).is_some();
    ctx.leave_default(&key);
    if derivable {
        let path = type_path(&reference.reference);
        Some(quote! { <#path as ::core::default::Default>::default() })
    } else {
        None
    }
}

fn primitive_default(prim: i32, slot: &Slot) -> Option<TokenStream> {
    match v1::PrimitiveType::try_from(prim).unwrap_or(v1::PrimitiveType::Unspecified) {
        v1::PrimitiveType::Integer => Some(numeric_tokens(slot.init_value.unwrap_or("0"), false)),
        v1::PrimitiveType::Float => Some(numeric_tokens(slot.init_value.unwrap_or("0"), true)),
        v1::PrimitiveType::Boolean => Some(bool_tokens(slot.init_value.unwrap_or("false"))),
        v1::PrimitiveType::String if slot.flag != Some(false) => {
            Some(quote! { ::std::string::String::new() })
        }
        v1::PrimitiveType::Bytes if slot.flag != Some(false) => {
            Some(quote! { ::std::vec::Vec::new() })
        }
        _ => None,
    }
}

fn array_default(ctx: &Ctx, array: &v1::ArrayType, slot: &Slot) -> Option<TokenStream> {
    let element = array.element.as_deref()?;
    let element_slot = Slot {
        init_value: None,
        declared_init: None,
        flag: slot.flag,
        same_package_only: slot.same_package_only,
    };
    if array.min == array.max {
        if array.max == 0 {
            return Some(quote! { [] });
        }
        let elem = slot_default(ctx, element, &element_slot)?;
        Some(quote! { ::core::array::from_fn(|_| #elem) })
    } else if array.min == 0 {
        Some(quote! { ::std::vec::Vec::new() })
    } else {
        let elem = slot_default(ctx, element, &element_slot)?;
        let count = count_tokens(array.min);
        Some(quote! { (0..#count).map(|_| #elem).collect() })
    }
}

fn map_default(ctx: &Ctx, map: &v1::MapType, slot: &Slot) -> Option<TokenStream> {
    // More than one entry would repeat the same key. The language defines no
    // distinct-key synthesis for a map init.
    if map.min > 1 {
        return None;
    }
    if map.min == 0 {
        return Some(quote! { ::std::vec::Vec::new() });
    }
    let key_slot = Slot {
        init_value: None,
        declared_init: None,
        flag: slot.flag,
        same_package_only: slot.same_package_only,
    };
    let value_slot = Slot {
        init_value: None,
        declared_init: None,
        flag: slot.flag,
        same_package_only: slot.same_package_only,
    };
    let key = slot_default(ctx, map.key.as_deref()?, &key_slot)?;
    let value = slot_default(ctx, map.value.as_deref()?, &value_slot)?;
    let count = count_tokens(map.min);
    Some(quote! { (0..#count).map(|_| (#key, #value)).collect() })
}

fn enum_default(name: &str, ed: &v1::Enum) -> Option<TokenStream> {
    // The value 0 if declared, else the lowest declared value (typl §5.8).
    // The lowering picks the member once, as `Enum.init_member`. An open
    // enum's init is a declared member too, never `Unknown`.
    let chosen = ed.values.get(ed.init_member? as usize)?;
    let name_id = ident(name);
    let variant = ident(&pascal_of(chosen.name.as_ref()));
    Some(quote! { #name_id::#variant })
}

fn enum_set_default(name: &str) -> TokenStream {
    // The empty set — no bits set (typl §5.8, §9).
    let name_id = ident(name);
    quote! { #name_id(0) }
}

fn union_default(ctx: &Ctx, name: &str, ud: &v1::Union) -> Option<TokenStream> {
    // The first arm's init (typl §5.8). The arm references a named type.
    let first = ud.arms.first()?;
    let reference = first.r#type.as_ref()?;
    let arm_default = named_type_default(ctx, reference)?;
    let name_id = ident(name);
    let variant = ident(crate::camel_of(first.name.as_ref()));
    Some(quote! { #name_id::#variant(#arm_default) })
}

fn count_tokens(value: u64) -> TokenStream {
    value.to_string().parse().unwrap_or_else(|_| quote! { 0 })
}
