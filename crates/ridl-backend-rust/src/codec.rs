//! The FlatBuffers payload codec, emitted into [`crate::generate`]'s output
//! (design note D-1 as amended).
//!
//! The codec as built, including what it does not promise and what is not
//! built, is `docs/design/flatbuffers-codec.md`. The design note this
//! module's comments cite by decision number is archived at
//! `docs/archive/2026-09-20-flatbuffers-codec-design.md`; read it for the
//! reasoning behind a decision, not for what the code does.
//!
//! For every declaration the projection names a root table for
//! ([`fb_projection::root_table`]) — which, since ADR-0019 decision 8, is
//! every declaration that projects a type at all: a struct over its own
//! table, a union over its wrapper, and a named scalar, an enum and an enum
//! set over a box table — this module emits, beside the domain type:
//!
//! - a view struct `<T>FbView<'a>`, the accessor D-3 asks for: it holds the
//!   verified bytes and a table offset and reads a field in place;
//! - the `Payload<FlatBuffers>` implementation, carrying `MAX_SIZE` as a
//!   literal (D-6), `encode` (D-2), `verify` (D-5) and `decode`;
//! - the free functions `__ridl_fb_encode_*`, `__ridl_fb_verify_*` and
//!   `__ridl_fb_decode_*`, one set per table the shape reaches, which is what
//!   lets a nested struct and an induced tuple struct be written from more
//!   than one place without repeating their bodies.
//!
//! The functions sit at the generated package's own module scope rather than
//! in a submodule, so a same-package reference is spelled exactly as
//! [`crate::type_path`] spells it everywhere else, and so they can read a
//! generated type's private inner value the way any other item of that module
//! can. Their names begin with `__ridl_fb_`, which no typl name collides with
//! (no typl name begins with an underscore), and end with the declared name
//! rather than its `snake_case`, so two declarations whose `snake_case`
//! agrees (`HTTPServer` beside `HttpServer`, which TYPL-009 accepts) get two
//! sets of functions rather than one name twice; each function allows the
//! `non_snake_case` lint the CamelCase tail draws (`docs/technotes/rust-backend-name-collisions.md`, X-15).
//!
//! Every primitive and prelude type written at package scope is written by its
//! `::core::` or `::std::` path, for the reason [`crate::class_tokens`] gives:
//! a typl declaration may carry any of those names.
//!
//! # What is withheld, and what is refused
//!
//! D-7's refusal is per-type, and this is where it is finally called. For a
//! root-table declaration whose [`fb_projection::max_size`] answers `None`,
//! the cause is attributed by [`crate::unbounded_member`]. A cause this
//! backend can name — an unbounded member, a member with no type, a layout
//! error, or an aggregate overflow — is a [`GenerateError`]. A cause it
//! cannot judge — a cross-package reference it does not resolve, or a
//! same-package cycle — withholds that one type's codec and nothing else,
//! which is the exemption §4a of the design note records.
//!
//! # The inline layout
//!
//! `ridl_ir::projection::flatbuffers` owns the slot ids, the union
//! discriminant and the size bound, because two emitters must agree on them.
//! The *inline* layout — which byte of a table a field starts at, and how
//! large the table is — is computed here, because only this emitter can
//! observe it: a `.fbs` schema states no offsets. The bound stays sound
//! whatever order is chosen, because it charges
//! [`fb_projection::ALIGN_SLACK`] once per vtable slot and once more for the
//! table's own `soffset`, which is the worst case any order can reach. The
//! order taken is declaration order, each field aligned to its own width,
//! which is what makes the encoding deterministic (D-8).

use std::collections::HashSet;

use proc_macro2::{Ident, Literal, TokenStream};
use quote::{format_ident, quote};
use ridl_ir::name::{camel_case, snake_case};
use ridl_ir::projection::flatbuffers as fb_projection;

use ridl_ir::codegen::v1;

use crate::{
    Ctx, GenerateError, ScalarBacking, allow_dead_code_if_internal, check_flatbuffers_bound,
    class_backing, declared, empty_enum_set, ident, model_type_tokens, or_empty_enum_set,
    pascal_of, tuple_name, type_path, vis_tokens, zero_is_legal,
};

/// The alignment every buffer this codec writes is finished at: eight, the
/// widest scalar the projection emits. The bound charges
/// [`fb_projection::ALIGN_SLACK`] for the root, so aligning every buffer to
/// eight is inside it whether or not a particular value needs it, and a
/// buffer whose length does not depend on which fields happened to be present
/// is one less thing for a reader in another language to get wrong.
const BUFFER_ALIGN: usize = 8;

/// Emits the codec for the package `ctx` was built over. An induced tuple's
/// generated struct is a table like any other and needs its own three
/// functions.
///
/// Also returns the types it emits a `Payload<FlatBuffers>` implementation
/// for, recorded during the same walk, so the transcode functions follow the
/// codec's own rule.
pub(crate) fn package_items(
    ctx: &Ctx,
) -> Result<(Vec<TokenStream>, Vec<crate::transcode::PayloadOwner>), GenerateError> {
    Codec { ctx }.items()
}

/// The owners of the views [`package_items`] emits, which the claim table
/// (`crate::claims`) claims before the codec runs: the declarations whose
/// root has a finite bound, by index into `Model.declarations`, and the
/// induced tuples reachable from them and from the tuples a root names
/// directly, by index into `Model.tuples`. A declaration whose codec is
/// withheld, and a tuple only it reaches, get no view, so they claim none.
pub(crate) struct ViewOwners {
    pub(crate) declarations: Vec<u32>,
    pub(crate) tuples: Vec<u32>,
}

/// See [`ViewOwners`]. The selection is the one `Codec::items` makes, read
/// from the same two places: a root's `bound` and `Codec::reachable_tuples`.
pub(crate) fn view_owners(ctx: &Ctx) -> ViewOwners {
    let codec = Codec { ctx };
    let roots: Vec<&v1::FbRoot> = codec
        .projection()
        .map(|projection| {
            projection
                .roots
                .iter()
                .filter(|root| matches!(root.bound, Some(v1::fb_root::Bound::MaxSize(_))))
                .collect()
        })
        .unwrap_or_default();
    ViewOwners {
        declarations: roots
            .iter()
            .filter(|root| root.tuple.is_none())
            .map(|root| root.declaration)
            .collect(),
        tuples: codec.reachable_tuples(&roots),
    }
}

struct Codec<'a> {
    ctx: &'a Ctx<'a>,
}

// ---------------------------------------------------------------------------
// The wire shape of one type position
// ---------------------------------------------------------------------------

/// What a value of one typl type position becomes in a FlatBuffers buffer.
#[derive(Debug, Clone)]
enum Wire {
    /// An inline scalar.
    Scalar(Scalar),
    /// An out-of-line UTF-8 string; `Some` when a named scalar wraps it.
    Text(Option<NamedScalar>, Option<v1::Scalar>),
    /// An out-of-line `[ubyte]`; `Some` when a named scalar wraps it.
    Bytes(Option<NamedScalar>, Option<v1::Scalar>),
    /// An offset to the table of the named generated type.
    Table(String),
    /// An offset to the wrapper table of the named generated union.
    Union(String),
    /// A vector. `min == max` is a fixed array, which decodes to `[T; N]`.
    Vector {
        element: Box<Wire>,
        min: u64,
        max: u64,
    },
    /// A vector of entry tables (typl §12.2).
    Map {
        entry: Box<Table>,
        min: u64,
        max: u64,
    },
}

impl Wire {
    /// The bytes this value occupies inside its table: its own width for a
    /// scalar, a `uoffset_t` for everything else.
    fn inline_width(&self) -> usize {
        match self {
            Wire::Scalar(scalar) => scalar.prim.width(),
            _ => 4,
        }
    }
}

/// A named scalar the codec constructs on the way back. Shared with the
/// proto3 codec (`crate::codec_proto3`), which reads the same two facts.
#[derive(Debug, Clone)]
pub(crate) struct NamedScalar {
    pub(crate) name: String,
    /// `new_unchecked` for a constrained type, `new` for a vacuous one whose
    /// `new` is infallible and `const` (`crate::scalar_ctor`).
    pub(crate) ctor: &'static str,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Prim {
    Bool,
    I8,
    U8,
    I16,
    U16,
    I32,
    U32,
    I64,
    U64,
    F32,
    F64,
}

impl Prim {
    fn width(self) -> usize {
        match self {
            Prim::Bool | Prim::I8 | Prim::U8 => 1,
            Prim::I16 | Prim::U16 => 2,
            Prim::I32 | Prim::U32 | Prim::F32 => 4,
            Prim::I64 | Prim::U64 | Prim::F64 => 8,
        }
    }

    /// The `ridl_rt::flatbuffers::Field` variant that carries it.
    fn field_variant(self) -> &'static str {
        match self {
            Prim::Bool => "Bool",
            Prim::I8 => "I8",
            Prim::U8 => "U8",
            Prim::I16 => "I16",
            Prim::U16 => "U16",
            Prim::I32 => "I32",
            Prim::U32 => "U32",
            Prim::I64 => "I64",
            Prim::U64 => "U64",
            Prim::F32 => "F32",
            Prim::F64 => "F64",
        }
    }

    fn read_fn(self) -> &'static str {
        match self {
            Prim::Bool => "read_bool",
            Prim::I8 => "read_i8",
            Prim::U8 => "read_u8",
            Prim::I16 => "read_i16",
            Prim::U16 => "read_u16",
            Prim::I32 => "read_i32",
            Prim::U32 => "read_u32",
            Prim::I64 => "read_i64",
            Prim::U64 => "read_u64",
            Prim::F32 => "read_f32",
            Prim::F64 => "read_f64",
        }
    }

    fn rust_name(self) -> &'static str {
        match self {
            Prim::Bool => "bool",
            Prim::I8 => "i8",
            Prim::U8 => "u8",
            Prim::I16 => "i16",
            Prim::U16 => "u16",
            Prim::I32 => "i32",
            Prim::U32 => "u32",
            Prim::I64 => "i64",
            Prim::U64 => "u64",
            Prim::F32 => "f32",
            Prim::F64 => "f64",
        }
    }

    /// The value a failed read is discharged with. `verify` makes it
    /// unreachable; it exists so that `decode` cannot fail.
    fn neutral(self) -> TokenStream {
        match self {
            Prim::Bool => quote! { false },
            Prim::F32 => quote! { 0.0f32 },
            Prim::F64 => quote! { 0.0f64 },
            other => {
                let literal: TokenStream = format!("0{}", other.rust_name())
                    .parse()
                    .unwrap_or_else(|_| quote! { 0 });
                literal
            }
        }
    }
}

/// How the domain value and the wire scalar convert into each other.
#[derive(Debug, Clone)]
enum Repr {
    /// The `boolean` primitive, or an inline `boolean` scalar.
    Bool,
    /// An `i64` in the language layer (typl Appendix D).
    Int,
    /// An `f64` in the language layer.
    Float,
    /// A named scalar over one of the three above.
    Named(NamedScalar),
    /// A generated enum. For a strict one, `#[repr(i64)]` with `TryFrom<i64>`:
    /// `first` is the variant a discharged read decodes to, and `zero` is the
    /// variant whose value is 0, which is what an absent field reads as, when
    /// the enum declares one. An `open` one converts through `From<i64>`,
    /// which is total: `verify` checks no value, and an absent field reads
    /// as `From(0)`. FlatBuffers encode refuses an open value outside int32
    /// before narrowing the domain integer.
    Enum {
        name: String,
        first: String,
        zero: Option<String>,
        open: bool,
    },
    /// A generated enum set: a `#[repr(transparent)]` newtype over `i64`,
    /// which converts through `TryFrom<i64>` when strict and through
    /// `From<i64>`, keeping every bit, when `open`.
    EnumSet { name: String, open: bool },
}

#[derive(Debug, Clone)]
struct Scalar {
    constraint: Option<v1::Scalar>,
    prim: Prim,
    repr: Repr,
    /// Whether 0, the FlatBuffers default, is a legal value of the type,
    /// decided at generation time: an enum declares a zero member, an enum
    /// set is always legal at 0 (the empty set), and a numeric scalar's
    /// range and step hold 0 ([`zero_is_legal`]). An absent non-optional
    /// field reads as 0 when this is true and is refused when it is not
    /// (driftsys/ridl#472).
    zero_legal: bool,
}

impl Scalar {
    /// The primitive-typed value to write, from a domain value expression.
    fn raw(&self, expr: TokenStream) -> TokenStream {
        let base = match &self.repr {
            Repr::Bool | Repr::Int | Repr::Float => quote! { #expr },
            Repr::Named(_) => quote! { #expr.get() },
            Repr::Enum { .. } | Repr::EnumSet { .. } => {
                quote! { ::core::primitive::i64::from(#expr) }
            }
        };
        match self.prim {
            Prim::Bool | Prim::I64 | Prim::F64 => base,
            other => {
                let ty = format_ident!("{}", other.rust_name());
                quote! { #base as ::core::primitive::#ty }
            }
        }
    }

    /// The `encode` statement that refuses the domain value `__s` of an open
    /// enum or enum set whose integer does not fit the field's primitive, with the
    /// contract error for an out-of-range value, naming the type. The
    /// primitive is fixed int32 for enums and the width inferred from the
    /// highest declared bit for enum sets.
    /// [`Scalar::raw`] narrows to it with `as`, which would drop the bits
    /// above it in silence; an open enum keeps every integer and an open enum
    /// set keeps every bit, so a value outside the width can reach the encoder
    /// through `From<i64>` or from an
    /// encoding of a wider scalar. Empty for every other scalar, and for a
    /// 64-bit primitive, which holds every `i64`.
    fn encode_check(&self) -> TokenStream {
        let name = match &self.repr {
            Repr::Enum {
                name, open: true, ..
            }
            | Repr::EnumSet { name, open: true } => name,
            _ => return quote! {},
        };
        if matches!(self.prim, Prim::I64 | Prim::U64) {
            return quote! {};
        }
        let ty = format_ident!("{}", self.prim.rust_name());
        let type_name = name.rsplit('.').next().unwrap_or(name);
        quote! {
            if ::core::primitive::#ty::try_from(::core::primitive::i64::from(__s)).is_err() {
                return ::core::result::Result::Err(
                    ::ridl_rt::payload::EncodeError::Contract(
                        ::ridl_rt::payload::Violation {
                            type_name: ::core::option::Option::Some(#type_name),
                            rule: ::ridl_rt::payload::Rule::Range,
                        },
                    ),
                );
            }
        }
    }

    /// The `Result<prim, Malformed>` read of this scalar.
    fn read(&self, buf: &TokenStream, at: &TokenStream) -> TokenStream {
        let call = format_ident!("{}", self.prim.read_fn());
        quote! { ::ridl_rt::flatbuffers::#call(#buf, #at) }
    }

    /// The language-layer value (`i64`, `f64` or `bool`) of a primitive read.
    ///
    /// The `u64` cast carries no parentheses of its own: every caller either
    /// uses the result as a whole expression or passes it as a sole call
    /// argument, where `as` binds tightly enough, and a redundant pair draws
    /// `unused_parens` in a consumer's build. The one caller that needs
    /// grouping — the borrow `verify` hands `check` — writes its own.
    fn widen(&self, raw: TokenStream) -> TokenStream {
        match self.prim {
            Prim::Bool | Prim::I64 | Prim::F64 => raw,
            Prim::U64 => quote! { #raw as ::core::primitive::i64 },
            Prim::F32 => quote! { ::core::primitive::f64::from(#raw) },
            _ => quote! { ::core::primitive::i64::from(#raw) },
        }
    }

    /// The domain value an absent non-optional field reads as: the
    /// FlatBuffers default, 0, as its own type spells it (driftsys/ridl#472).
    /// `verify` has already refused an absent field whose type excludes 0
    /// ([`Scalar::verify_absent`]), so for an enum this is its zero member;
    /// the first variant stands in only where `verify` makes the read
    /// unreachable.
    fn decode_default(&self) -> TokenStream {
        let zero = self.domain_zero();
        match &self.repr {
            Repr::Bool | Repr::Int | Repr::Float => zero,
            Repr::Named(named) => {
                let ty = type_path(&named.name);
                let ctor = format_ident!("{}", named.ctor);
                quote! { #ty::#ctor(#zero) }
            }
            Repr::Enum {
                name, open: true, ..
            } => {
                let ty = type_path(name);
                quote! { <#ty as ::core::convert::From<::core::primitive::i64>>::from(0i64) }
            }
            Repr::Enum {
                name, first, zero, ..
            } => {
                let ty = type_path(name);
                let variant = ident(zero.as_ref().unwrap_or(first));
                quote! { #ty::#variant }
            }
            Repr::EnumSet { name, .. } => empty_enum_set(name),
        }
    }

    /// The value of a non-optional field: `inner`, over the field's position
    /// `__p`, when `field` — a `ridl_rt::flatbuffers::field` call — finds the
    /// slot, and [`Scalar::decode_default`] when it does not. Shared by
    /// `decode`, the view accessors and a box, which read an absent field the
    /// same way.
    fn read_or_default(&self, field: &TokenStream, inner: &TokenStream) -> TokenStream {
        let default = self.decode_default();
        quote! {
            match #field {
                ::core::result::Result::Ok(::core::option::Option::Some(__p)) => #inner,
                _ => #default,
            }
        }
    }

    /// What `verify` does with an absent non-optional field
    /// (driftsys/ridl#472): nothing when 0, the FlatBuffers default, is a
    /// legal value of the field's type, and `MissingRequired` when it is not.
    /// Which of the two is decided at generation time ([`Scalar::zero_legal`]),
    /// so no check runs in the generated code.
    fn verify_absent(&self) -> TokenStream {
        if self.zero_legal {
            quote! {}
        } else {
            missing_required()
        }
    }

    /// 0 in the language layer's type: `i64`, `f64` or `bool`, the type
    /// [`Scalar::widen`] produces.
    fn domain_zero(&self) -> TokenStream {
        match self.prim {
            Prim::Bool => quote! { false },
            Prim::F32 | Prim::F64 => quote! { 0.0f64 },
            _ => quote! { 0i64 },
        }
    }

    /// The domain value, from bytes `verify` has already accepted.
    fn decode(&self, buf: &TokenStream, at: &TokenStream) -> TokenStream {
        let read = self.read(buf, at);
        let neutral = self.prim.neutral();
        let widened = self.widen(quote! { #read.unwrap_or(#neutral) });
        match &self.repr {
            Repr::Bool | Repr::Int | Repr::Float => widened,
            Repr::Named(named) => {
                let ty = type_path(&named.name);
                let ctor = format_ident!("{}", named.ctor);
                quote! { #ty::#ctor(#widened) }
            }
            Repr::Enum {
                name, open: true, ..
            }
            | Repr::EnumSet { name, open: true } => {
                let ty = type_path(name);
                quote! {
                    <#ty as ::core::convert::From<::core::primitive::i64>>::from(#widened)
                }
            }
            Repr::Enum { name, first, .. } => {
                let ty = type_path(name);
                let variant = ident(first);
                quote! {
                    <#ty as ::core::convert::TryFrom<::core::primitive::i64>>::try_from(#widened)
                        .unwrap_or(#ty::#variant)
                }
            }
            Repr::EnumSet { name, .. } => {
                let ty = type_path(name);
                let or_empty = or_empty_enum_set(name);
                quote! {
                    <#ty as ::core::convert::TryFrom<::core::primitive::i64>>::try_from(#widened)
                        #or_empty
                }
            }
        }
    }
}

// ---------------------------------------------------------------------------
// A table and its slots
// ---------------------------------------------------------------------------

/// The two forms one value is reached by while encoding.
///
/// A scalar is read out by value and every other shape by reference, and
/// which of the two a given position hands over depends on where it sits: a
/// struct field is a place, a vector element is already a reference. Carrying
/// both keeps every generated expression free of a `&*` or a `*&` that rustc
/// warns about in a consumer's build. Shared with the proto3 codec
/// (`crate::codec_proto3`), whose positions are the same two.
#[derive(Clone)]
pub(crate) struct Operand {
    /// A place expression of the value's own type.
    pub(crate) place: TokenStream,
    /// An expression of type `&T`.
    pub(crate) reference: TokenStream,
    /// Whether the value is reached through a binding that is already a
    /// reference, rather than as a place of its own type.
    borrowed: bool,
}

impl Operand {
    /// An expression a method is called on without borrowing again: the
    /// place for an owned value, the binding for a reference. `get`,
    /// `as_str` and `as_slice` already return references, so a `&` before
    /// the call draws `clippy::needless_borrow`.
    pub(crate) fn receiver(&self) -> &TokenStream {
        if self.borrowed {
            &self.reference
        } else {
            &self.place
        }
    }

    /// A place and the reference taken from it: a struct field, or a
    /// position of a map entry's pair.
    pub(crate) fn owned(place: TokenStream) -> Self {
        Operand {
            reference: quote! { &#place },
            place,
            borrowed: false,
        }
    }

    /// A binding that is already a reference: a vector element, or the inside
    /// of an `Option`.
    pub(crate) fn borrowed(reference: TokenStream) -> Self {
        Operand {
            place: quote! { *#reference },
            reference,
            borrowed: true,
        }
    }
}

/// How one slot's value is reached from the value being encoded.
#[derive(Debug, Clone)]
enum Access {
    /// A named field of a struct or an induced tuple struct.
    Field(String),
    /// A position of the `(K, V)` pair a map entry is encoded from.
    Position(usize),
}

#[derive(Debug, Clone)]
struct Slot {
    /// The FlatBuffers id, which is the vtable slot.
    id: u16,
    /// The field's first byte, measured from the start of the table.
    offset: u16,
    wire: Wire,
    optional: bool,
    /// The typl name, used for the accessor and for the decoded field.
    name: String,
    /// The lowered type, which is what the accessor's return type is read
    /// from.
    field_type: v1::Type,
    access: Access,
}

impl Slot {
    fn operand(&self, base: &TokenStream) -> Operand {
        match &self.access {
            Access::Field(name) => {
                let field = ident(&snake_case(name));
                Operand::owned(quote! { #base.#field })
            }
            Access::Position(index) => {
                let position = Literal::usize_unsuffixed(*index);
                Operand::owned(quote! { #base.#position })
            }
        }
    }
}

/// One named field on its way to becoming a [`Slot`], before the inline
/// layout has placed it.
struct Entry {
    id: u16,
    name: String,
    field_type: v1::Type,
    wire: Wire,
}

#[derive(Debug, Clone)]
struct Table {
    slots: Vec<Slot>,
    /// The table's inline size, which its vtable states.
    size: usize,
    /// The alignment its first byte needs.
    align: usize,
    /// The number of vtable entries: one per id up to the highest one used,
    /// which is [`fb_projection::TableLayout::vtable_slots`].
    vtable_slots: u16,
}

/// Places `widths` in declaration order, each aligned to its own width, after
/// the four bytes a table begins with — the signed offset back to its vtable.
///
/// Returns the offsets, the table's inline size and its alignment.
fn place(widths: &[usize]) -> (Vec<u16>, usize, usize) {
    let mut cursor = 4usize;
    let mut align = 4usize;
    let mut offsets = Vec::with_capacity(widths.len());
    for width in widths {
        let width = *width;
        cursor = cursor.div_ceil(width) * width;
        offsets.push(cursor as u16);
        cursor += width;
        align = align.max(width);
    }
    (offsets, cursor.max(4), align)
}

/// The name of the view of `owner`, a declared name or an induced tuple's
/// name: `<Owner>FbView`. The claim table (`crate::claims`) claims the name
/// this returns.
pub(crate) fn view_ident(owner: &str) -> Ident {
    format_ident!("{}FbView", ident(owner))
}

/// The three function names of one owner, spelled from the declared name
/// through [`crate::ident`] — the same spelling [`view_ident`] uses — rather
/// than through `snake_case`, which is not injective over the names TYPL-009
/// accepts. `format_ident!` strips a raw identifier's `r#`, so a keyword
/// owner still spells a plain suffix, and the injective keyword escape keeps
/// `Self` and `Self_` apart.
fn encode_ident(owner: &str) -> Ident {
    format_ident!("__ridl_fb_encode_{}", ident(owner))
}

fn verify_ident(owner: &str) -> Ident {
    format_ident!("__ridl_fb_verify_{}", ident(owner))
}

fn decode_ident(owner: &str) -> Ident {
    format_ident!("__ridl_fb_decode_{}", ident(owner))
}

/// One parameter of a table function, underscored when the table has no slot
/// and the body therefore reads nothing. A table with no slot is what an
/// interaction with no parameter induces (driftsys/ridl#713); the generated
/// crate is built under `-D warnings`, so an unread parameter must not be
/// named.
fn param_binding(name: &str, used: bool) -> Ident {
    if used {
        format_ident!("{}", name)
    } else {
        format_ident!("_{}", name)
    }
}

/// An owner as written at a *reference* site: the declared name for a type of
/// this package, and the dotted reference for one of another package of the
/// same build (driftsys/ridl#467).
///
/// The four `*_ident` functions above name an item where it is **defined**,
/// which is always this package — every root the codec emits comes from
/// `self.package.decls`, so a definition never carries a module prefix. The
/// four `*_path` functions below name one where it is **used**, which may be
/// another package's module in the tree `ridlc` writes.
///
/// This is why every `__ridl_fb_*` function is emitted `pub(crate)` rather
/// than as the bare `fn` it was before #467: a caller may now sit in another
/// module of the emitted crate. The emitted crate is one crate per build, so
/// `pub(crate)` reaches every generated caller and adds nothing to the
/// crate's public surface. The generated `check` of a named scalar carries
/// the same visibility, for the same reason, and says so where it is
/// emitted.
fn split_owner(owner: &str) -> (Option<&str>, &str) {
    match owner.rsplit_once('.') {
        Some((package, name)) => (Some(package), name),
        None => (None, owner),
    }
}

/// The path to the item `id(name)` of `owner`: the bare item for a local
/// owner, and for a foreign one the item behind [`crate::package_prefix`],
/// the prefix [`crate::type_path`] uses. So a view named like a child package
/// (`<Name>FbView` beside a package `<pkg>.<Name>FbView`) is reached through
/// `__ridl_package` as a type is (driftsys/ridl#416).
fn owner_path(owner: &str, id: impl Fn(&str) -> Ident) -> TokenStream {
    let (package, name) = split_owner(owner);
    let id = id(name);
    match package {
        Some(package) => {
            let prefix = crate::package_prefix(package, &id);
            quote! { #prefix #id }
        }
        None => quote! { #id },
    }
}

fn view_path(owner: &str) -> TokenStream {
    owner_path(owner, view_ident)
}

fn encode_path(owner: &str) -> TokenStream {
    owner_path(owner, encode_ident)
}

fn verify_path(owner: &str) -> TokenStream {
    owner_path(owner, verify_ident)
}

fn decode_path(owner: &str) -> TokenStream {
    owner_path(owner, decode_ident)
}

/// The `verify` statement for an absent field that carries no value: a
/// non-optional string, bytes, table, union or collection, or a scalar or
/// enum whose type excludes 0 ([`Scalar::verify_absent`]). The proto3 codec
/// writes the same statement for the same rule.
pub(crate) fn missing_required() -> TokenStream {
    quote! {
        return ::core::result::Result::Err(
            ::ridl_rt::payload::VerifyError::Structure(
                ::ridl_rt::payload::Malformed::MissingRequired,
            ),
        );
    }
}

/// What `verify` does when a non-optional field is absent. A scalar or an
/// enum reads as the FlatBuffers default unless its type excludes 0
/// ([`Scalar::verify_absent`], driftsys/ridl#472); anything else is an offset
/// with no default, so its absence is `MissingRequired`.
fn verify_absent(wire: &Wire) -> TokenStream {
    match wire {
        Wire::Scalar(scalar) => scalar.verify_absent(),
        _ => missing_required(),
    }
}

/// The `verify` statement for one field: `present` over the field's position
/// `__p` when the slot is present, `absent` when it is not. An absent field
/// that needs no statement is written as an `if let`, because a `match` with an
/// empty arm is what clippy's `single_match` refuses in a consumer's build.
fn verify_field(field: &TokenStream, present: &TokenStream, absent: &TokenStream) -> TokenStream {
    if absent.is_empty() {
        quote! {
            if let ::core::option::Option::Some(__p) = #field {
                #present
            }
        }
    } else {
        quote! {
            match #field {
                ::core::option::Option::Some(__p) => { #present }
                ::core::option::Option::None => { #absent }
            }
        }
    }
}

/// The typl constraint check for a named scalar's value, over a borrow
/// (design note D-4). `value` is an expression
/// already of `check`'s own parameter type — `&f64`/`&i64`/`&bool` for a
/// numeric or boolean backing, `&str` for a string backing, `&[u8]` for a
/// bytes backing (`crate::check_param_type`).
///
/// `None` when the type is vacuous (`crate::emit_vacuous_type_def`): such a
/// type emits no `check`, because it has no constraint to check, so this is
/// exactly [`NamedScalar::ctor`]'s two cases — `"new_unchecked"` (a
/// constrained type, which does emit `check`) and `"new"` (a vacuous one,
/// which does not).
///
/// Shared with the proto3 codec, which checks a named scalar at the same
/// positions through the same generated `check`.
pub(crate) fn named_scalar_check(named: &NamedScalar, value: TokenStream) -> Option<TokenStream> {
    if named.ctor != "new_unchecked" {
        return None;
    }
    // The owner may name another package of the build (driftsys/ridl#467), so
    // this is a path rather than an identifier.
    let ty = type_path(&named.name);
    Some(quote! {
        #ty::check(#value)
            .map_err(::ridl_rt::payload::VerifyError::Contract)?;
    })
}

/// Checks an anonymous scalar without requiring a generated newtype. Numeric
/// wire values use their received precision for the step reconstruction check.
/// Shared with the proto3 codec.
pub(crate) fn scalar_constraint_check(
    sc: &v1::Scalar,
    owner: &str,
    value: TokenStream,
    wire_f32: bool,
) -> TokenStream {
    let checks = crate::constraint_checks_with_precision(sc, owner, quote! { __value }, wire_f32);
    quote! {
        (|| -> ::core::result::Result<(), ::ridl_rt::payload::Violation> {
            let __value = #value;
            #checks
            ::core::result::Result::Ok(())
        })().map_err(::ridl_rt::payload::VerifyError::Contract)?;
    }
}

// ---------------------------------------------------------------------------
// Emission
// ---------------------------------------------------------------------------

impl<'a> Codec<'a> {
    /// Resolves a type reference against this package first and then the
    /// others of the build, returning the declaration and the owner string a
    /// reference site writes (driftsys/ridl#467).
    ///
    /// The owner is the bare declared name for a type of this package, and the
    /// dotted reference for one of another package — which is what
    /// [`split_owner`] reads back to decide whether a path carries a module
    /// prefix. A same-package name shadows a foreign one, which is the
    /// resolution order the rest of the backend already uses.
    fn resolve(&self, reference: &v1::TypeRef) -> Option<(&'a v1::Declaration, String)> {
        if reference.package.is_empty() {
            return None;
        }
        if reference.package == self.scope_package() {
            let decl = self.ctx.declaration(reference.index)?;
            return Some((decl, declared(decl.name.as_ref()).to_string()));
        }
        let foreign = self.ctx.model.foreign.get(reference.index as usize)?;
        Some((foreign.declaration.as_ref()?, reference.reference.clone()))
    }

    /// The name of the package this model was lowered for.
    fn scope_package(&self) -> &str {
        self.ctx
            .model
            .scope
            .as_ref()
            .map(|scope| scope.package.as_str())
            .unwrap_or_default()
    }

    /// The projection the lowering carries for this package.
    fn projection(&self) -> Option<&'a v1::FlatBuffersProjection> {
        self.ctx.model.flatbuffers.as_ref()
    }

    /// The number of vtable entries the projection gives one of its tables,
    /// found by what induced it.
    fn vtable_slots_of(&self, want: &v1::fb_table::Source) -> Option<u32> {
        self.projection()?
            .tables
            .iter()
            .find(|table| table.source.as_ref() == Some(want))
            .map(|table| table.vtable_slots)
    }

    fn items(
        &self,
    ) -> Result<(Vec<TokenStream>, Vec<crate::transcode::PayloadOwner>), GenerateError> {
        let mut owners: Vec<crate::transcode::PayloadOwner> = Vec::new();
        let mut roots: Vec<&v1::FbRoot> = Vec::new();
        let mut tuple_roots: Vec<&v1::FbRoot> = Vec::new();
        let mut withheld: Vec<&v1::FbRoot> = Vec::new();
        let empty = Vec::new();
        let all = self
            .projection()
            .map(|projection| &projection.roots)
            .unwrap_or(&empty);
        // A declaration the projection gives no root has none to size; the
        // `roots` list is exactly the declarations `root_table` names, in
        // declaration order.
        for root in all {
            // A root that names a tuple has no declaration to read — its
            // `declaration` is written as 0 and must be ignored — so it is
            // sorted on its own, and the codec of the induced struct it
            // names is emitted from the tuple walk below
            // (driftsys/ridl#713). A tuple root with no finite bound gets no
            // `Payload` implementation; the descriptor emitter refuses its
            // interface before naming that implementation.
            if root.tuple.is_some() {
                if matches!(root.bound, Some(v1::fb_root::Bound::MaxSize(_))) {
                    tuple_roots.push(root);
                }
                continue;
            }
            match root.bound.as_ref() {
                Some(v1::fb_root::Bound::MaxSize(_)) => roots.push(root),
                // D-7's refusal, wired in per type. An `Ok` here means the
                // cause is one this backend cannot judge, so the type
                // carries no codec and says so.
                _ => {
                    check_flatbuffers_bound(self.ctx, root.declaration)?;
                    withheld.push(root);
                }
            }
        }

        let mut items: Vec<TokenStream> = Vec::new();
        for root in &withheld {
            items.push(self.withheld_note(root)?);
        }
        for root in &roots {
            let visibility = self.declaration_of(root)?.visibility;
            items.extend(
                self.decl_items(root, &mut owners)?
                    .into_iter()
                    .map(|item| allow_dead_code_if_internal(visibility, item)),
            );
        }
        let reachable = {
            let mut seeds = roots.clone();
            seeds.extend(tuple_roots.iter().copied());
            self.reachable_tuples(&seeds)
        };
        for index in reachable {
            let induced = self.ctx.tuple(index).ok_or_else(|| GenerateError {
                message: "the lowered model names a tuple it does not carry".to_string(),
            })?;
            let table = self.tuple_table(induced)?;
            items.extend(
                self.table_items(tuple_name(induced), induced.visibility, &table)?
                    .into_iter()
                    .map(|item| allow_dead_code_if_internal(induced.visibility, item)),
            );
            // A tuple a root names crosses the wire on its own, so it carries
            // the `Payload` implementation a declaration root carries: the
            // descriptor's reservation row names its `MAX_SIZE`
            // (driftsys/ridl#713).
            if let Some(root) = tuple_roots.iter().find(|root| root.tuple == Some(index)) {
                owners.push(crate::transcode::PayloadOwner {
                    name: tuple_name(induced).to_string(),
                    visibility: induced.visibility,
                });
                items.push(allow_dead_code_if_internal(
                    induced.visibility,
                    self.payload_impl(root, tuple_name(induced))?,
                ));
            }
        }
        Ok((items, owners))
    }

    /// The note left in the generated source where a codec is withheld.
    ///
    /// A type this backend cannot judge gets no `Payload<FlatBuffers>`
    /// implementation, which a consumer otherwise meets as an unsatisfied
    /// trait bound in their own crate, far from the cause. The note names the
    /// type and the member that could not be judged, so what the consumer
    /// meets is a reason.
    ///
    /// A cross-package reference is no longer one of those causes: since
    /// driftsys/ridl#467 the codec is handed the other packages of the build
    /// and resolves one. What remains is a same-package cycle and a stream.
    ///
    /// It is a `const` rather than a bare comment because `quote!` emits
    /// tokens, and a doc attribute is the only comment that survives into
    /// `prettyplease`'s output. The name cannot collide with a typl constant,
    /// because no typl name begins with an underscore, and it is spelled from
    /// the declared name rather than its upper-cased `snake_case`, so two
    /// withheld declarations whose `snake_case` agrees leave two notes; the
    /// item allows the naming lint the CamelCase tail draws.
    fn withheld_note(&self, root: &v1::FbRoot) -> Result<TokenStream, GenerateError> {
        let decl = self.declaration_of(root)?;
        let owner = declared(decl.name.as_ref());
        let name = format_ident!("__RIDL_FB_NO_CODEC_{}", ident(owner));
        let members: &[String] = match root.bound.as_ref() {
            Some(v1::fb_root::Bound::Unbounded(unbounded)) => &unbounded.unjudgeable_members,
            _ => &[],
        };
        // Which causes are possible depends on what this call was handed. A
        // caller that passed the other packages of the build resolves a
        // cross-package reference, so only a cycle and a stream are left; a
        // caller that passed none — `generate`, which is
        // `generate_with(package, &[])` — cannot resolve one, and a
        // cross-package reference is a cause again. Naming the causes the
        // other case has would make this note false for the reference that
        // produced it, which is how it read before driftsys/ridl#467 was
        // closed for the pipeline but not for `generate`.
        let causes = if self.scope_others().is_empty() {
            "a reference into another package, which this call was handed no \
             package to resolve, a same-package cycle, or a stream"
        } else {
            "a same-package cycle, or a stream"
        };
        let cause = if members.is_empty() {
            " No member of it could be judged.".to_string()
        } else {
            format!(
                " The member{} {} reach{} a reference this backend does not resolve — {causes}.",
                if members.len() == 1 { "" } else { "s" },
                members
                    .iter()
                    .map(|member| format!("`{member}`"))
                    .collect::<Vec<_>>()
                    .join(", "),
                if members.len() == 1 { "es" } else { "" },
            )
        };
        let headline = format!(" `{owner}` carries no `Payload<FlatBuffers>` implementation.");
        // Withholding the codec is a silent omission in the sense ADR-0016
        // decision 6 and ADR-0017 decision 4 rule out, and it is deliberate
        // for now. That is a maintainer's fact, so it stays here rather than
        // in the generated doc.
        Ok(quote! {
            #[doc = #headline]
            ///
            #[doc = #cause]
            /// A reference into another package of the same build resolves
            /// when the caller hands the codec that build, which
            /// `ridl build --emit rust` does and a bare `generate` does not;
            /// a resolved one is named by a path through the emitted module
            /// tree. The causes above are the ones this call could meet.
            /// A type that reaches itself, and a stream, which has no single
            /// value to size, are never resolvable by any caller.
            #[allow(dead_code, non_upper_case_globals)]
            const #name: () = ();
        })
    }

    /// The declaration one projection root belongs to.
    fn declaration_of(&self, root: &v1::FbRoot) -> Result<&'a v1::Declaration, GenerateError> {
        self.ctx
            .declaration(root.declaration)
            .ok_or_else(|| GenerateError {
                message: "the FlatBuffers projection names a declaration the lowered model does \
                          not carry"
                    .to_string(),
            })
    }

    /// The other packages of the build, as the lowering was handed them.
    fn scope_others(&self) -> &'a [String] {
        self.ctx
            .model
            .scope
            .as_ref()
            .map(|scope| scope.others.as_slice())
            .unwrap_or_default()
    }

    /// The induced tuples reachable from `roots`, in discovery order.
    ///
    /// A root that names a tuple reaches that tuple itself; a root that names
    /// a declaration reaches the tuples its fields hold.
    ///
    /// Only a reached tuple gets functions. A tuple induced by a declaration
    /// whose codec was withheld has no caller, and emitting its functions
    /// would put dead code in a consumer's build.
    fn reachable_tuples(&self, roots: &[&v1::FbRoot]) -> Vec<u32> {
        let mut found: Vec<u32> = Vec::new();
        let mut seen: HashSet<u32> = HashSet::new();
        let mut queue: Vec<&'a v1::Type> = Vec::new();

        for root in roots {
            if let Some(index) = root.tuple {
                let Some(tuple) = self.ctx.tuple(index) else {
                    continue;
                };
                if !tuple_name(tuple).is_empty() && seen.insert(index) {
                    found.push(index);
                    for field in &tuple.fields {
                        if let Some(ty) = field.r#type.as_ref() {
                            queue.push(ty);
                        }
                    }
                }
                continue;
            }
            let Some(decl) = self.ctx.declaration(root.declaration) else {
                continue;
            };
            if let Some(v1::declaration::Kind::Struct(def)) = decl.kind.as_ref() {
                for slot in &def.slots {
                    if let Some(v1::slot::Occupant::Field(field)) = slot.occupant.as_ref()
                        && let Some(ty) = field.r#type.as_ref()
                    {
                        queue.push(ty);
                    }
                }
            }
        }

        let mut index = 0;
        while index < queue.len() {
            let ty = queue[index];
            index += 1;
            match ty.kind.as_ref() {
                Some(v1::r#type::Kind::Tuple(reference)) => {
                    let Some(tuple) = self.ctx.tuple(reference.index) else {
                        continue;
                    };
                    if !tuple_name(tuple).is_empty() && seen.insert(reference.index) {
                        found.push(reference.index);
                        for field in &tuple.fields {
                            if let Some(inner) = field.r#type.as_ref() {
                                queue.push(inner);
                            }
                        }
                    }
                }
                Some(v1::r#type::Kind::Array(array)) => {
                    if let Some(element) = array.element.as_deref() {
                        queue.push(element);
                    }
                }
                Some(v1::r#type::Kind::Map(map)) => {
                    if let Some(key) = map.key.as_deref() {
                        queue.push(key);
                    }
                    if let Some(value) = map.value.as_deref() {
                        queue.push(value);
                    }
                }
                _ => {}
            }
        }
        found
    }

    fn decl_items(
        &self,
        root: &v1::FbRoot,
        owners: &mut Vec<crate::transcode::PayloadOwner>,
    ) -> Result<Vec<TokenStream>, GenerateError> {
        let decl = self.declaration_of(root)?;
        let owner = declared(decl.name.as_ref());
        match decl.kind.as_ref() {
            Some(v1::declaration::Kind::Struct(def)) => {
                let table = self.struct_table(root.declaration, owner, def)?;
                let mut items = self.table_items(owner, decl.visibility, &table)?;
                items.push(self.payload_impl(root, owner)?);
                owners.push(crate::transcode::PayloadOwner {
                    name: owner.to_string(),
                    visibility: decl.visibility,
                });
                Ok(items)
            }
            Some(v1::declaration::Kind::Union(def)) => {
                let mut items = self.union_items(decl, def)?;
                items.push(self.payload_impl(root, owner)?);
                owners.push(crate::transcode::PayloadOwner {
                    name: owner.to_string(),
                    visibility: decl.visibility,
                });
                Ok(items)
            }
            // A named scalar, an enum and an enum set are rooted in a box
            // table (ADR-0019 decision 8).
            Some(
                v1::declaration::Kind::Scalar(_)
                | v1::declaration::Kind::Enum(_)
                | v1::declaration::Kind::EnumSet(_),
            ) => {
                let mut items = self.root_box_items(decl, root.declaration)?;
                items.push(self.payload_impl(root, owner)?);
                owners.push(crate::transcode::PayloadOwner {
                    name: owner.to_string(),
                    visibility: decl.visibility,
                });
                Ok(items)
            }
            // `root_table` admits nothing else.
            _ => Ok(Vec::new()),
        }
    }

    // -----------------------------------------------------------------
    // Classification
    // -----------------------------------------------------------------

    /// The wire shape of one type position, read from the lowered model:
    /// every reference is already resolved and every induced tuple already
    /// named, so this classifies rather than resolves.
    fn wire(&self, ty: &v1::Type) -> Result<Wire, GenerateError> {
        match ty.kind.as_ref() {
            Some(v1::r#type::Kind::Primitive(primitive)) => {
                match v1::PrimitiveType::try_from(*primitive).ok() {
                    Some(v1::PrimitiveType::Boolean) => Ok(Wire::Scalar(Scalar {
                        constraint: None,
                        prim: Prim::Bool,
                        repr: Repr::Bool,
                        zero_legal: true,
                    })),
                    Some(v1::PrimitiveType::Integer) => Ok(Wire::Scalar(Scalar {
                        constraint: None,
                        prim: Prim::I64,
                        repr: Repr::Int,
                        zero_legal: true,
                    })),
                    Some(v1::PrimitiveType::Float) => Ok(Wire::Scalar(Scalar {
                        constraint: None,
                        prim: Prim::F64,
                        repr: Repr::Float,
                        zero_legal: true,
                    })),
                    // A bare `string` or `bytes` carries no length bound, so
                    // it has no finite bound and the type was refused before
                    // this point (typl §15.3 keeps it out of a field position
                    // anyway).
                    _ => Err(GenerateError {
                        message: "a FlatBuffers codec cannot carry an unbounded primitive"
                            .to_string(),
                    }),
                }
            }
            Some(v1::r#type::Kind::Inline(sc)) => self.scalar_wire(sc, None),
            Some(v1::r#type::Kind::Named(reference)) => self.named_wire(reference),
            Some(v1::r#type::Kind::Array(array)) => {
                let element = array.element.as_deref().ok_or_else(|| GenerateError {
                    message: "an array carries no element type".to_string(),
                })?;
                self.refuse_optional(element, "an array element")?;
                Ok(Wire::Vector {
                    element: Box::new(self.wire(element)?),
                    min: array.min,
                    max: array.max,
                })
            }
            Some(v1::r#type::Kind::Map(map)) => {
                let key = map.key.as_deref().ok_or_else(|| GenerateError {
                    message: "a map carries no key type".to_string(),
                })?;
                let value = map.value.as_deref().ok_or_else(|| GenerateError {
                    message: "a map carries no value type".to_string(),
                })?;
                // Defence in depth: `ridl check` already refuses an optional
                // map key (TYPL-209), so no checked source reaches this.
                self.refuse_optional(key, "a map key")?;
                self.refuse_optional(value, "a map value")?;
                let entry = self.map_entry_table(
                    self.wire(key)?,
                    key.clone(),
                    self.wire(value)?,
                    value.clone(),
                );
                Ok(Wire::Map {
                    entry: Box::new(entry),
                    min: map.min,
                    max: map.max,
                })
            }
            // A tuple generates a named struct, which is a table like any
            // other (typl §11). The lowering named it.
            Some(v1::r#type::Kind::Tuple(reference)) => Ok(Wire::Table(
                self.ctx.tuple_name(reference.index).to_string(),
            )),
            _ => Err(GenerateError {
                message: "a FlatBuffers codec cannot carry this type position".to_string(),
            }),
        }
    }

    /// The wire shape of one resolved reference: the declaration it names
    /// decides, and the owner string is the bare declared name for a type of
    /// this package and the dotted reference for one of another package,
    /// which is what [`split_owner`] reads back.
    fn named_wire(&self, reference: &v1::TypeRef) -> Result<Wire, GenerateError> {
        let Some((decl, owner)) = self.resolve(reference) else {
            let text = &reference.reference;
            return Err(GenerateError {
                message: format!(
                    "`{text}` resolves in no package of this build, so no FlatBuffers codec can \
                     be emitted for it"
                ),
            });
        };
        self.declaration_wire(decl, owner, &reference.reference)
    }

    /// [`Codec::named_wire`] once the declaration is in hand — the form a
    /// root box takes, where the declaration is the one being emitted rather
    /// than one a field names.
    fn declaration_wire(
        &self,
        decl: &v1::Declaration,
        owner: String,
        reference: &str,
    ) -> Result<Wire, GenerateError> {
        let name = declared(decl.name.as_ref());
        match decl.kind.as_ref() {
            Some(v1::declaration::Kind::Scalar(sc)) => self.scalar_wire(
                sc,
                Some(NamedScalar {
                    name: owner.clone(),
                    ctor: if sc.vacuous { "new" } else { "new_unchecked" },
                }),
            ),
            Some(v1::declaration::Kind::Enum(def)) => {
                // A strict enum decodes a discharged read as its first
                // variant, so it needs one. An open enum decodes every value
                // through `From<i64>` and may declare none (TYPL-413 warns).
                let first = match def.values.first() {
                    Some(first) => pascal_of(first.name.as_ref()),
                    None if def.open => String::new(),
                    None => {
                        return Err(GenerateError {
                            message: format!(
                                "`{name}` declares no value, so no FlatBuffers codec can decode one"
                            ),
                        });
                    }
                };
                let zero = def
                    .zero_member
                    .and_then(|index| def.values.get(index as usize))
                    .map(|zero| pascal_of(zero.name.as_ref()));
                Ok(Wire::Scalar(Scalar {
                    constraint: None,
                    // Every typl enum is emitted at one underlying width,
                    // `int`, which is what the projection charges it.
                    prim: Prim::I32,
                    // An open enum admits every integer, 0 included.
                    zero_legal: zero.is_some() || def.open,
                    repr: Repr::Enum {
                        name: owner.clone(),
                        // The variant `emit_enum` declared, which is the
                        // pinned `pascal_case` spelling.
                        first,
                        zero,
                        open: def.open,
                    },
                }))
            }
            Some(v1::declaration::Kind::EnumSet(def)) => Ok(Wire::Scalar(Scalar {
                constraint: None,
                prim: int_prim(def.width).ok_or_else(|| GenerateError {
                    message: format!("`{name}` carries no integer width"),
                })?,
                repr: Repr::EnumSet {
                    name: owner.clone(),
                    open: def.open,
                },
                zero_legal: true,
            })),
            Some(v1::declaration::Kind::Struct(_)) => Ok(Wire::Table(owner.clone())),
            Some(v1::declaration::Kind::Union(_)) => Ok(Wire::Union(owner.clone())),
            _ => Err(GenerateError {
                message: format!(
                    "`{reference}` names a declaration a FlatBuffers codec cannot carry"
                ),
            }),
        }
    }

    /// An `optional` marker is a table field's property. A FlatBuffers vector
    /// has no absent element and a map entry no absent half, so a `?` in one
    /// of those positions is refused rather than silently written as present.
    fn refuse_optional(&self, ty: &v1::Type, what: &str) -> Result<(), GenerateError> {
        if ty.optional {
            return Err(GenerateError {
                message: format!(
                    "{what} is optional, which FlatBuffers cannot represent — only a table field \
                     may be absent"
                ),
            });
        }
        Ok(())
    }

    fn scalar_wire(
        &self,
        sc: &v1::Scalar,
        named: Option<NamedScalar>,
    ) -> Result<Wire, GenerateError> {
        let backing = class_backing(sc.class);
        match &sc.width {
            Some(v1::scalar::Width::IntWidth(width)) => {
                let prim = int_prim(*width).ok_or_else(|| GenerateError {
                    message: "a scalar carries no integer width".to_string(),
                })?;
                Ok(Wire::Scalar(Scalar {
                    constraint: Some(sc.clone()),
                    prim,
                    repr: scalar_repr(named, backing),
                    zero_legal: zero_is_legal(sc.constraint.as_ref()),
                }))
            }
            Some(v1::scalar::Width::FloatWidth(width)) => {
                let prim = match v1::FloatWidth::try_from(*width).ok() {
                    Some(v1::FloatWidth::F32) => Prim::F32,
                    Some(v1::FloatWidth::F64) => Prim::F64,
                    _ => {
                        return Err(GenerateError {
                            message: "a scalar carries no float width".to_string(),
                        });
                    }
                };
                Ok(Wire::Scalar(Scalar {
                    constraint: Some(sc.clone()),
                    prim,
                    repr: scalar_repr(named, backing),
                    zero_legal: zero_is_legal(sc.constraint.as_ref()),
                }))
            }
            None => match backing {
                ScalarBacking::Boolean => Ok(Wire::Scalar(Scalar {
                    constraint: Some(sc.clone()),
                    prim: Prim::Bool,
                    repr: scalar_repr(named, backing),
                    zero_legal: zero_is_legal(sc.constraint.as_ref()),
                })),
                ScalarBacking::String => Ok(Wire::Text(named, Some(sc.clone()))),
                ScalarBacking::Bytes => Ok(Wire::Bytes(named, Some(sc.clone()))),
                // A unit backing implies float and always carries a derived
                // width, so it never reaches here (typl §5.1).
                ScalarBacking::Float | ScalarBacking::Integer => Err(GenerateError {
                    message: "a numeric scalar carries no width".to_string(),
                }),
            },
        }
    }

    // -----------------------------------------------------------------
    // Tables
    // -----------------------------------------------------------------

    fn struct_table(
        &self,
        index: u32,
        owner: &str,
        def: &v1::Struct,
    ) -> Result<Table, GenerateError> {
        let vtable_slots = self
            .vtable_slots_of(&v1::fb_table::Source::StructDeclaration(index))
            .ok_or_else(|| GenerateError {
                message: format!("the FlatBuffers projection describes no table for `{owner}`"),
            })?;
        let mut entries: Vec<Entry> = Vec::new();
        for slot in &def.slots {
            let Some(v1::slot::Occupant::Field(field)) = slot.occupant.as_ref() else {
                // A reserved tombstone holds its id and emits no field
                // (typl §7.4), so it takes no inline bytes here.
                continue;
            };
            let name = declared(field.name.as_ref());
            let Some(ty) = field.r#type.as_ref() else {
                return Err(GenerateError {
                    message: format!("`{owner}.{name}` carries no type"),
                });
            };
            let id = u16::try_from(slot.ordinal.saturating_sub(1)).map_err(|_| GenerateError {
                message: format!(
                    "`{owner}.{name}` has ordinal {}, which a FlatBuffers vtable cannot carry",
                    slot.ordinal
                ),
            })?;
            let wire = self.wire(ty)?;
            entries.push(Entry {
                id,
                name: name.to_string(),
                field_type: ty.clone(),
                wire,
            });
        }
        self.assemble(owner, u64::from(vtable_slots), entries)
    }

    fn tuple_table(&self, induced: &v1::InducedTuple) -> Result<Table, GenerateError> {
        let owner = tuple_name(induced);
        let table = induced.flatbuffers_table.ok_or_else(|| GenerateError {
            message: format!("the FlatBuffers projection describes no table for `{owner}`"),
        })?;
        let vtable_slots = self
            .projection()
            .and_then(|projection| projection.tables.get(table as usize))
            .map(|table| table.vtable_slots)
            .ok_or_else(|| GenerateError {
                message: format!("the FlatBuffers projection describes no table for `{owner}`"),
            })?;
        let mut entries: Vec<Entry> = Vec::new();
        for (index, field) in induced.fields.iter().enumerate() {
            let name = declared(field.name.as_ref());
            let Some(ty) = field.r#type.as_ref() else {
                return Err(GenerateError {
                    message: format!("`{owner}.{name}` carries no type"),
                });
            };
            let id = u16::try_from(index).map_err(|_| GenerateError {
                message: format!(
                    "`{owner}` has more tuple fields than a FlatBuffers vtable can carry"
                ),
            })?;
            let wire = self.wire(ty)?;
            entries.push(Entry {
                id,
                name: name.to_string(),
                field_type: ty.clone(),
                wire,
            });
        }
        self.assemble(owner, u64::from(vtable_slots), entries)
    }

    fn map_entry_table(
        &self,
        key: Wire,
        key_type: v1::Type,
        value: Wire,
        value_type: v1::Type,
    ) -> Table {
        let widths = vec![key.inline_width(), value.inline_width()];
        let (offsets, size, align) = place(&widths);
        Table {
            slots: vec![
                Slot {
                    id: fb_projection::MAP_ENTRY_KEY_ID as u16,
                    offset: offsets[0],
                    wire: key,
                    optional: false,
                    name: "key".to_string(),
                    field_type: key_type,
                    access: Access::Position(0),
                },
                Slot {
                    id: fb_projection::MAP_ENTRY_VALUE_ID as u16,
                    offset: offsets[1],
                    wire: value,
                    optional: false,
                    name: "value".to_string(),
                    field_type: value_type,
                    access: Access::Position(1),
                },
            ],
            size,
            align,
            vtable_slots: 2,
        }
    }

    fn assemble(
        &self,
        owner: &str,
        vtable_slots: u64,
        entries: Vec<Entry>,
    ) -> Result<Table, GenerateError> {
        let widths: Vec<usize> = entries
            .iter()
            .map(|entry| entry.wire.inline_width())
            .collect();
        let (offsets, size, align) = place(&widths);
        if size > usize::from(u16::MAX) {
            return Err(GenerateError {
                message: format!(
                    "`{owner}` needs a {size}-byte FlatBuffers table, and a vtable states a \
                     table's size as a u16"
                ),
            });
        }
        let vtable_slots = u16::try_from(vtable_slots).map_err(|_| GenerateError {
            message: format!("`{owner}` needs more vtable slots than a FlatBuffers table carries"),
        })?;
        let slots = entries
            .into_iter()
            .zip(offsets)
            .map(|(entry, offset)| Slot {
                id: entry.id,
                offset,
                optional: entry.field_type.optional,
                access: Access::Field(entry.name.clone()),
                name: entry.name,
                field_type: entry.field_type,
                wire: entry.wire,
            })
            .collect();
        Ok(Table {
            slots,
            size,
            align,
            vtable_slots,
        })
    }

    // -----------------------------------------------------------------
    // A table's view and its three functions
    // -----------------------------------------------------------------

    fn table_items(
        &self,
        owner: &str,
        visibility: i32,
        table: &Table,
    ) -> Result<Vec<TokenStream>, GenerateError> {
        let vis = vis_tokens(visibility);
        let ty = ident(owner);
        let view = view_ident(owner);
        let allow_name = crate::allow_type_name(&view);
        let doc =
            format!(" A `{owner}` value in FlatBuffers bytes, read in place without copying it.");

        let mut accessors: Vec<TokenStream> = Vec::new();
        for slot in &table.slots {
            accessors.push(self.accessor(owner, visibility, slot)?);
        }

        let view_item = quote! {
            #[doc = #doc]
            ///
            /// A scalar, a string, a byte sequence and a nested table are
            /// read in place and allocate nothing. A union and a collection
            /// are decoded on access instead: a union's arms and a
            /// collection's elements have no one view type to hand back.
            #[derive(Debug, Clone, Copy, PartialEq, Eq)]
            #[allow(deprecated)]
            #allow_name
            #vis struct #view<'a> {
                // `pub(crate)`, not private: since driftsys/ridl#467 the codec of
                // another package of this build names this view by a path and
                // builds it with a struct literal, which needs both fields where
                // it stands. One crate per build, so this adds nothing to the
                // crate's public surface.
                pub(crate) buf: &'a [::core::primitive::u8],
                pub(crate) table: ::core::primitive::usize,
            }

            // `bytes` is a trait method and not an inherent one, so a field
            // whose accessor is named `bytes` does not meet it: the accessor
            // wins the dot call, and the buffer is reached through the
            // trait's path (driftsys/ridl#587).
            #[allow(deprecated)]
            impl<'a> ::ridl_rt::payload::View<'a> for #view<'a> {
                fn bytes(&self) -> &'a [::core::primitive::u8] {
                    self.buf
                }
            }

            #[allow(deprecated)]
            impl<'a> #view<'a> {
                #(#accessors)*
            }
        };

        Ok(vec![
            view_item,
            self.table_encode_fn(owner, &ty, table)?,
            self.table_verify_fn(owner, table)?,
            self.table_decode_fn(owner, &ty, table)?,
        ])
    }

    fn accessor(
        &self,
        owner: &str,
        visibility: i32,
        slot: &Slot,
    ) -> Result<TokenStream, GenerateError> {
        let vis = vis_tokens(visibility);
        let name = ident(&snake_case(&slot.name));
        let id = Literal::u16_suffixed(slot.id);
        let width = Literal::usize_suffixed(slot.wire.inline_width());
        let inner = self.view_expr(&slot.wire, &quote! { __p })?;
        let inner_ty = self.view_type(&slot.wire, &slot.field_type);
        // The doc names the projected field, not the typl spelling. The
        // written name reaches no generated site, which is what ADR-0016's
        // pinned transform means and what
        // `a_struct_field_name_is_projected_to_snake_case` pins.
        let doc = format!(" Reads `{owner}`'s `{}` field in place.", name);
        if slot.optional {
            Ok(quote! {
                #[doc = #doc]
                #vis fn #name(&self) -> ::core::option::Option<#inner_ty> {
                    match ::ridl_rt::flatbuffers::field(self.buf, self.table, #id, #width) {
                        ::core::result::Result::Ok(::core::option::Option::Some(__p)) => {
                            ::core::option::Option::Some(#inner)
                        }
                        _ => ::core::option::Option::None,
                    }
                }
            })
        } else if let Wire::Scalar(scalar) = &slot.wire {
            // An absent scalar or enum reads as the FlatBuffers default
            // (driftsys/ridl#472): there is no slot to read it from.
            let read = scalar.read_or_default(
                &quote! { ::ridl_rt::flatbuffers::field(self.buf, self.table, #id, #width) },
                &inner,
            );
            Ok(quote! {
                #[doc = #doc]
                #vis fn #name(&self) -> #inner_ty {
                    #read
                }
            })
        } else {
            Ok(quote! {
                #[doc = #doc]
                #vis fn #name(&self) -> #inner_ty {
                    let __p = ::ridl_rt::flatbuffers::field(self.buf, self.table, #id, #width)
                        .unwrap_or(::core::option::Option::None)
                        .unwrap_or(0usize);
                    #inner
                }
            })
        }
    }

    /// What an accessor hands back: the domain value for a scalar and for a
    /// collection, a borrow for a string and for bytes, a nested view for a
    /// table and for a union.
    fn view_type(&self, wire: &Wire, ty: &v1::Type) -> TokenStream {
        match wire {
            Wire::Text(_, _) => quote! { &'a ::core::primitive::str },
            Wire::Bytes(_, _) => quote! { &'a [::core::primitive::u8] },
            Wire::Table(name) | Wire::Union(name) => {
                let view = view_path(name);
                quote! { #view<'a> }
            }
            _ => {
                let bare = v1::Type {
                    optional: false,
                    kind: ty.kind.clone(),
                };
                model_type_tokens(self.ctx, &bare)
            }
        }
    }

    fn view_expr(&self, wire: &Wire, at: &TokenStream) -> Result<TokenStream, GenerateError> {
        Ok(match wire {
            Wire::Text(_, _) => quote! {
                ::ridl_rt::flatbuffers::string(self.buf, #at).unwrap_or("")
            },
            Wire::Bytes(_, _) => quote! {
                {
                    let __v = ::ridl_rt::flatbuffers::vector(self.buf, #at, 1usize)
                        .unwrap_or(::ridl_rt::flatbuffers::Vector { len: 0, first: 0 });
                    self.buf.get(__v.first..__v.first + __v.len).unwrap_or(&[])
                }
            },
            Wire::Table(name) | Wire::Union(name) => {
                let view = view_path(name);
                quote! {
                    #view {
                        buf: self.buf,
                        table: ::ridl_rt::flatbuffers::follow(self.buf, #at).unwrap_or(0usize),
                    }
                }
            }
            other => self.decode_expr(other, &quote! { self.buf }, at)?,
        })
    }

    // -----------------------------------------------------------------
    // encode
    // -----------------------------------------------------------------

    fn table_encode_fn(
        &self,
        owner: &str,
        ty: &Ident,
        table: &Table,
    ) -> Result<TokenStream, GenerateError> {
        let name = encode_ident(owner);
        let value_param = param_binding("value", !table.slots.is_empty());
        let body = self.table_encode_body(owner, table, &quote! { value })?;
        // Writes the value as a FlatBuffers table and returns its position.
        // An internal: no doc.
        Ok(quote! {
            #[allow(deprecated, non_snake_case)]
            pub(crate) fn #name(
                #value_param: &#ty,
                builder: &mut ::ridl_rt::flatbuffers::Builder<'_>,
            ) -> ::core::result::Result<
                ::ridl_rt::flatbuffers::Pos,
                ::ridl_rt::payload::EncodeError,
            > {
                #body
            }
        })
    }

    /// The statements that write one table. Each field's value expression
    /// writes whatever that field places out of line as it is evaluated, so
    /// every child reaches the buffer before the table that names it, which
    /// is what a back-to-front builder needs.
    fn table_encode_body(
        &self,
        owner: &str,
        table: &Table,
        value: &TokenStream,
    ) -> Result<TokenStream, GenerateError> {
        let size = Literal::usize_suffixed(table.size);
        let align = Literal::usize_suffixed(table.align);
        let slots = Literal::u16_suffixed(table.vtable_slots);

        if table.slots.is_empty() {
            return Ok(quote! { builder.push_table(#size, #align, #slots, &[]) });
        }

        let count = Literal::usize_suffixed(table.slots.len());
        let mut writes: Vec<TokenStream> = Vec::new();
        for slot in &table.slots {
            let id = Literal::u16_suffixed(slot.id);
            let offset = Literal::u16_suffixed(slot.offset);
            if slot.optional {
                let field =
                    self.encode_field(owner, &slot.wire, &Operand::borrowed(quote! { __v }))?;
                let access = slot.operand(value).place;
                writes.push(quote! {
                    if let ::core::option::Option::Some(__v) = &#access {
                        __fields[__n] = ::ridl_rt::flatbuffers::TableField {
                            slot: #id,
                            offset: #offset,
                            value: #field,
                        };
                        __n += 1;
                    }
                });
            } else {
                let field = self.encode_field(owner, &slot.wire, &slot.operand(value))?;
                writes.push(quote! {
                    __fields[__n] = ::ridl_rt::flatbuffers::TableField {
                        slot: #id,
                        offset: #offset,
                        value: #field,
                    };
                    __n += 1;
                });
            }
        }

        Ok(quote! {
            // A placeholder the writes below overwrite. Only `&__fields[..__n]`
            // is read, so a slot never filled is never seen.
            let mut __fields = [::ridl_rt::flatbuffers::TableField {
                slot: 0u16,
                offset: 4u16,
                value: ::ridl_rt::flatbuffers::Field::Bool(false),
            }; #count];
            let mut __n = 0usize;
            #(#writes)*
            builder.push_table(#size, #align, #slots, &__fields[..__n])
        })
    }

    fn encode_field(
        &self,
        owner: &str,
        wire: &Wire,
        expr: &Operand,
    ) -> Result<TokenStream, GenerateError> {
        Ok(match wire {
            Wire::Scalar(scalar) => {
                let variant = format_ident!("{}", scalar.prim.field_variant());
                let place = &expr.place;
                let raw = scalar.raw(quote! { __s });
                let check = scalar.encode_check();
                // The value is bound before it is converted, so that a place
                // like `*__v` never has a method call or a cast attached
                // straight to it.
                quote! {
                    {
                        let __s = #place;
                        #check
                        ::ridl_rt::flatbuffers::Field::#variant(#raw)
                    }
                }
            }
            other => {
                let pos = self.encode_pos(owner, other, expr)?;
                quote! { ::ridl_rt::flatbuffers::Field::Offset(#pos) }
            }
        })
    }

    /// An out-of-line object: the expression writes it and evaluates to its
    /// position.
    fn encode_pos(
        &self,
        owner: &str,
        wire: &Wire,
        expr: &Operand,
    ) -> Result<TokenStream, GenerateError> {
        let reference = &expr.reference;
        let receiver = expr.receiver();
        Ok(match wire {
            Wire::Scalar(_) => {
                return Err(GenerateError {
                    message: "a FlatBuffers scalar is written inline, not out of line".to_string(),
                });
            }
            Wire::Text(named, constraint) => {
                let text = match named {
                    Some(_) => quote! { #receiver.get() },
                    None => quote! { #receiver.as_str() },
                };
                let check = inline_length_check(owner, named.is_none(), constraint.as_ref(), true);
                if check.is_empty() {
                    quote! { builder.push_string(#text)? }
                } else {
                    quote! {{
                        let __s = #text;
                        #check
                        builder.push_string(__s)?
                    }}
                }
            }
            Wire::Bytes(named, constraint) => {
                let bytes = match named {
                    Some(_) => quote! { #receiver.get() },
                    None => quote! { #receiver.as_slice() },
                };
                let check = inline_length_check(owner, named.is_none(), constraint.as_ref(), false);
                if check.is_empty() {
                    quote! { builder.push_vector(#bytes, 1usize)? }
                } else {
                    quote! {{
                        let __s = #bytes;
                        #check
                        builder.push_vector(__s, 1usize)?
                    }}
                }
            }
            Wire::Table(name) | Wire::Union(name) => {
                let call = encode_path(name);
                quote! { #call(#reference, builder)? }
            }
            Wire::Vector { element, min, max } => {
                let width = element.inline_width();
                let stride = Literal::usize_suffixed(width);
                // An exact count makes the Rust type `[T; N]`, whose length is
                // `N` for every value, so there is nothing for the sender to
                // get wrong and no check to emit.
                let count = if min == max {
                    TokenStream::new()
                } else {
                    encode_count_check(owner, *min, *max, &quote! { __c })
                };
                match element.as_ref() {
                    Wire::Scalar(scalar) => {
                        let raw = scalar.raw(quote! { __s });
                        let check = scalar.encode_check();
                        // `scalar.raw` hands back a `bool` unchanged for a
                        // `boolean` backing, because the inline-scalar write
                        // site (`Field::Bool`) takes a `bool` directly. A
                        // vector element is written as bytes instead, and
                        // `bool` has no `to_le_bytes`, so this site widens it
                        // to `u8` first — one byte, matching `Prim::Bool`'s
                        // own width (driftsys/ridl#518).
                        let raw = match scalar.prim {
                            Prim::Bool => quote! { #raw as ::core::primitive::u8 },
                            _ => raw,
                        };
                        // A one-byte element needs no multiplication, and
                        // `clippy::identity_op` rejects `* 1usize`.
                        let capacity = if width == 1 {
                            quote! { __c.len() }
                        } else {
                            quote! { __c.len() * #stride }
                        };
                        quote! {
                            {
                                let __c = #reference;
                                #count
                                let mut __bytes: ::std::vec::Vec<::core::primitive::u8> =
                                    ::std::vec::Vec::with_capacity(#capacity);
                                for __e in __c.iter() {
                                    let __s = *__e;
                                    #check
                                    let __r = #raw;
                                    __bytes.extend_from_slice(&__r.to_le_bytes());
                                }
                                builder.push_vector(&__bytes, #stride)?
                            }
                        }
                    }
                    other => {
                        let pos =
                            self.encode_pos(owner, other, &Operand::borrowed(quote! { __e }))?;
                        quote! {
                            {
                                let __c = #reference;
                                #count
                                let mut __offsets: ::std::vec::Vec<::ridl_rt::flatbuffers::Pos> =
                                    ::std::vec::Vec::with_capacity(__c.len());
                                for __e in __c.iter() {
                                    __offsets.push(#pos);
                                }
                                builder.push_offset_vector(&__offsets)?
                            }
                        }
                    }
                }
            }
            Wire::Map { entry, min, max } => {
                let body = self.table_encode_body(owner, entry, &quote! { __e })?;
                let count = encode_count_check(owner, *min, *max, &quote! { __c });
                quote! {
                    {
                        let __c = #reference;
                        #count
                        let mut __offsets: ::std::vec::Vec<::ridl_rt::flatbuffers::Pos> =
                            ::std::vec::Vec::with_capacity(__c.len());
                        for __e in __c.iter() {
                            __offsets.push({ #body }?);
                        }
                        builder.push_offset_vector(&__offsets)?
                    }
                }
            }
        })
    }

    // -----------------------------------------------------------------
    // verify
    // -----------------------------------------------------------------

    fn table_verify_fn(&self, owner: &str, table: &Table) -> Result<TokenStream, GenerateError> {
        let name = verify_ident(owner);
        let used = !table.slots.is_empty();
        let buf_param = param_binding("buf", used);
        let table_param = param_binding("table", used);
        let body = self.table_verify_body(owner, table)?;
        // Checks the FlatBuffers table at `table` against the declaration's
        // shape: the structure, enum discriminants, collection bounds, map key
        // uniqueness, and named and anonymous scalar ranges, steps and
        // lengths. Pattern checks require `validate-pattern`. An internal: no
        // doc.
        Ok(quote! {
            #[allow(deprecated, non_snake_case)]
            pub(crate) fn #name(
                #buf_param: &[::core::primitive::u8],
                #table_param: ::core::primitive::usize,
            ) -> ::core::result::Result<(), ::ridl_rt::payload::VerifyError> {
                #body
                ::core::result::Result::Ok(())
            }
        })
    }

    fn table_verify_body(&self, owner: &str, table: &Table) -> Result<TokenStream, GenerateError> {
        let mut checks: Vec<TokenStream> = Vec::new();
        for slot in &table.slots {
            let id = Literal::u16_suffixed(slot.id);
            let width = Literal::usize_suffixed(slot.wire.inline_width());
            let present = self.verify_at(owner, &slot.wire, &quote! { __p })?;
            let absent = if slot.optional {
                quote! {}
            } else {
                verify_absent(&slot.wire)
            };
            checks.push(verify_field(
                &quote! {
                    ::ridl_rt::flatbuffers::field(buf, table, #id, #width)
                        .map_err(::ridl_rt::payload::VerifyError::Structure)?
                },
                &present,
                &absent,
            ));
        }
        Ok(quote! { #(#checks)* })
    }

    /// The structural walk of one value, plus every typl constraint this
    /// codec checks: an enum and an enum-set discriminant, a collection's
    /// declared element count, and — over a borrow, through the `check`
    /// associated function beside `new` on the type itself — a named
    /// scalar's own range, length and pattern.
    fn verify_at(
        &self,
        owner: &str,
        wire: &Wire,
        at: &TokenStream,
    ) -> Result<TokenStream, GenerateError> {
        let buf = quote! { buf };
        Ok(match wire {
            Wire::Scalar(scalar) => {
                let read = scalar.read(&buf, at);
                match &scalar.repr {
                    // An open enum or enum set admits every value, so the
                    // read is checked for its structure alone.
                    Repr::Enum { open: true, .. } | Repr::EnumSet { open: true, .. } => {
                        quote! {
                            #read.map_err(::ridl_rt::payload::VerifyError::Structure)?;
                        }
                    }
                    Repr::Enum { name, .. } | Repr::EnumSet { name, .. } => {
                        let ty = type_path(name);
                        let widened = scalar.widen(quote! { __raw });
                        quote! {
                            let __raw = #read
                                .map_err(::ridl_rt::payload::VerifyError::Structure)?;
                            <#ty as ::core::convert::TryFrom<::core::primitive::i64>>::try_from(#widened)
                                .map_err(::ridl_rt::payload::VerifyError::Contract)?;
                        }
                    }
                    Repr::Named(named) => {
                        let widened = scalar.widen(quote! { __raw });
                        let check = named_scalar_check(named, quote! { &(#widened) });
                        quote! {
                            let __raw = #read.map_err(::ridl_rt::payload::VerifyError::Structure)?;
                            #check
                        }
                    }
                    _ => {
                        let check = scalar.constraint.as_ref().map(|sc| {
                            let name = match &scalar.repr {
                                Repr::Named(named) => {
                                    named.name.rsplit('.').next().unwrap_or(owner)
                                }
                                _ => owner,
                            };
                            scalar_constraint_check(
                                sc,
                                name,
                                scalar.widen(quote! { __raw }),
                                scalar.prim == Prim::F32,
                            )
                        });
                        quote! {
                            let __raw = #read.map_err(::ridl_rt::payload::VerifyError::Structure)?;
                            #check
                        }
                    }
                }
            }
            Wire::Text(named, constraint) => {
                let check = named
                    .as_ref()
                    .and_then(|named| named_scalar_check(named, quote! { __s }))
                    .or_else(|| {
                        constraint
                            .as_ref()
                            .filter(|_| named.is_none())
                            .map(|sc| scalar_constraint_check(sc, owner, quote! { __s }, false))
                    });
                match check {
                    Some(check) => quote! {
                        let __s = ::ridl_rt::flatbuffers::string(buf, #at)
                            .map_err(::ridl_rt::payload::VerifyError::Structure)?;
                        #check
                    },
                    None => quote! {
                        ::ridl_rt::flatbuffers::string(buf, #at)
                            .map_err(::ridl_rt::payload::VerifyError::Structure)?;
                    },
                }
            }
            Wire::Bytes(named, constraint) => {
                let value = quote! { &buf[__v.first..__v.first + __v.len] };
                let check = named
                    .as_ref()
                    .and_then(|named| named_scalar_check(named, value.clone()))
                    .or_else(|| {
                        constraint
                            .as_ref()
                            .filter(|_| named.is_none())
                            .map(|sc| scalar_constraint_check(sc, owner, value.clone(), false))
                    });
                match check {
                    Some(check) => quote! {
                        let __v = ::ridl_rt::flatbuffers::vector(buf, #at, 1usize)
                            .map_err(::ridl_rt::payload::VerifyError::Structure)?;
                        #check
                    },
                    None => quote! {
                        ::ridl_rt::flatbuffers::vector(buf, #at, 1usize)
                            .map_err(::ridl_rt::payload::VerifyError::Structure)?;
                    },
                }
            }
            Wire::Table(name) | Wire::Union(name) => {
                let call = verify_path(name);
                quote! {
                    let __t = ::ridl_rt::flatbuffers::follow(buf, #at)
                        .map_err(::ridl_rt::payload::VerifyError::Structure)?;
                    #call(buf, __t)?;
                }
            }
            Wire::Vector { element, min, max } => {
                let stride = Literal::usize_suffixed(element.inline_width());
                let inner = self.verify_at(owner, element, &quote! { __at })?;
                let count = count_check(owner, *min, *max);
                quote! {
                    let __v = ::ridl_rt::flatbuffers::vector(buf, #at, #stride)
                        .map_err(::ridl_rt::payload::VerifyError::Structure)?;
                    #count
                    for __i in 0..__v.len {
                        let __at = __v.element(__i, #stride);
                        #inner
                    }
                }
            }
            Wire::Map { entry, min, max } => {
                let inner = self.table_verify_body(owner, entry)?;
                let count = count_check(owner, *min, *max);
                let key = &entry.slots[0];
                let key_id = Literal::u16_suffixed(key.id);
                let key_width = Literal::usize_suffixed(key.wire.inline_width());
                let key_field = quote! {
                    ::ridl_rt::flatbuffers::field(buf, table, #key_id, #key_width)
                        .map_err(::ridl_rt::payload::VerifyError::Structure)?
                };
                let key_value = match &key.wire {
                    Wire::Scalar(scalar) => {
                        let read = scalar.read(&quote! { buf }, &quote! { __key_at });
                        let zero = scalar.prim.neutral();
                        quote! { match #key_field {
                            ::core::option::Option::Some(__key_at) => #read
                                .map_err(::ridl_rt::payload::VerifyError::Structure)?,
                            ::core::option::Option::None => #zero,
                        } }
                    }
                    Wire::Text(_, _) => quote! {
                        ::ridl_rt::flatbuffers::string(buf, #key_field.unwrap_or(0usize))
                            .map_err(::ridl_rt::payload::VerifyError::Structure)?
                    },
                    Wire::Bytes(_, _) => quote! {
                        {
                            let __key_vec = ::ridl_rt::flatbuffers::vector(buf, #key_field.unwrap_or(0usize), 1usize)
                                .map_err(::ridl_rt::payload::VerifyError::Structure)?;
                            &buf[__key_vec.first..__key_vec.first + __key_vec.len]
                        }
                    },
                    _ => {
                        return Err(GenerateError {
                            message: "a map key is not a scalar".to_string(),
                        });
                    }
                };
                quote! {
                    let __v = ::ridl_rt::flatbuffers::vector(buf, #at, 4usize)
                        .map_err(::ridl_rt::payload::VerifyError::Structure)?;
                    #count
                    for __i in 0..__v.len {
                        let table = ::ridl_rt::flatbuffers::follow(buf, __v.element(__i, 4usize))
                            .map_err(::ridl_rt::payload::VerifyError::Structure)?;
                        #inner
                        let __key = #key_value;
                        // Previous entries have already passed structural and
                        // contract validation. Compare borrowed keys without
                        // allocating an index from an untrusted vector length.
                        for __previous in 0..__i {
                            let __previous_key = {
                                let table = ::ridl_rt::flatbuffers::follow(buf, __v.element(__previous, 4usize))
                                    .map_err(::ridl_rt::payload::VerifyError::Structure)?;
                                #key_value
                            };
                            if __previous_key == __key {
                                return ::core::result::Result::Err(::ridl_rt::payload::VerifyError::Contract(
                                    ::ridl_rt::payload::Violation { type_name: ::core::option::Option::Some(#owner), rule: ::ridl_rt::payload::Rule::Unique }
                                ));
                            }
                        }
                    }
                }
            }
        })
    }

    // -----------------------------------------------------------------
    // decode
    // -----------------------------------------------------------------

    fn table_decode_fn(
        &self,
        owner: &str,
        ty: &Ident,
        table: &Table,
    ) -> Result<TokenStream, GenerateError> {
        let name = decode_ident(owner);
        let used = !table.slots.is_empty();
        let buf_param = param_binding("buf", used);
        let table_param = param_binding("table", used);
        let mut fields: Vec<TokenStream> = Vec::new();
        for slot in &table.slots {
            let field = ident(&snake_case(&slot.name));
            let value = self.slot_decode_expr(slot, &quote! { buf }, &quote! { table })?;
            fields.push(quote! { #field: #value });
        }
        // Builds the value from the FlatBuffers table at `table`. An
        // internal: no doc. It cannot fail. An absent non-optional scalar or
        // enum field reads as its FlatBuffers default — 0, or the enum's zero
        // member — which is a value `verify` accepted (driftsys/ridl#472). Any
        // other read that could fail is discharged with the neutral value of
        // its own type — zero, the empty string or collection, the first
        // declared enum variant — and `verify` is what makes those branches
        // unreachable. A named scalar is built with its unchecked constructor
        // (`new_unchecked`) over a value `verify` has already range-checked
        // (`check`), so this never re-checks and never fails.
        Ok(quote! {
            #[allow(deprecated, non_snake_case)]
            pub(crate) fn #name(#buf_param: &[::core::primitive::u8], #table_param: ::core::primitive::usize) -> #ty {
                #ty { #(#fields),* }
            }
        })
    }

    fn slot_decode_expr(
        &self,
        slot: &Slot,
        buf: &TokenStream,
        table: &TokenStream,
    ) -> Result<TokenStream, GenerateError> {
        let id = Literal::u16_suffixed(slot.id);
        let width = Literal::usize_suffixed(slot.wire.inline_width());
        let inner = self.decode_expr(&slot.wire, buf, &quote! { __p })?;
        Ok(if slot.optional {
            quote! {
                match ::ridl_rt::flatbuffers::field(#buf, #table, #id, #width) {
                    ::core::result::Result::Ok(::core::option::Option::Some(__p)) => {
                        ::core::option::Option::Some(#inner)
                    }
                    _ => ::core::option::Option::None,
                }
            }
        } else if let Wire::Scalar(scalar) = &slot.wire {
            // An absent scalar or enum reads as the FlatBuffers default
            // (driftsys/ridl#472): there is no slot to read it from.
            scalar.read_or_default(
                &quote! { ::ridl_rt::flatbuffers::field(#buf, #table, #id, #width) },
                &inner,
            )
        } else {
            quote! {
                {
                    let __p = ::ridl_rt::flatbuffers::field(#buf, #table, #id, #width)
                        .unwrap_or(::core::option::Option::None)
                        .unwrap_or(0usize);
                    #inner
                }
            }
        })
    }

    fn decode_expr(
        &self,
        wire: &Wire,
        buf: &TokenStream,
        at: &TokenStream,
    ) -> Result<TokenStream, GenerateError> {
        Ok(match wire {
            Wire::Scalar(scalar) => scalar.decode(buf, at),
            Wire::Text(named, _) => {
                let text = quote! {
                    ::std::string::String::from(
                        ::ridl_rt::flatbuffers::string(#buf, #at).unwrap_or(""),
                    )
                };
                match named {
                    Some(named) => {
                        let ty = type_path(&named.name);
                        let ctor = format_ident!("{}", named.ctor);
                        quote! { #ty::#ctor(#text) }
                    }
                    None => text,
                }
            }
            Wire::Bytes(named, _) => {
                let bytes = quote! {
                    {
                        let __v = ::ridl_rt::flatbuffers::vector(#buf, #at, 1usize)
                            .unwrap_or(::ridl_rt::flatbuffers::Vector { len: 0, first: 0 });
                        #buf.get(__v.first..__v.first + __v.len).unwrap_or(&[]).to_vec()
                    }
                };
                match named {
                    Some(named) => {
                        let ty = type_path(&named.name);
                        let ctor = format_ident!("{}", named.ctor);
                        quote! { #ty::#ctor(#bytes) }
                    }
                    None => bytes,
                }
            }
            Wire::Table(name) | Wire::Union(name) => {
                let call = decode_path(name);
                quote! {
                    #call(#buf, ::ridl_rt::flatbuffers::follow(#buf, #at).unwrap_or(0usize))
                }
            }
            Wire::Vector { element, min, max } => {
                let stride = Literal::usize_suffixed(element.inline_width());
                let inner = self.decode_expr(element, buf, &quote! { __at })?;
                if min == max {
                    quote! {
                        {
                            let __v = ::ridl_rt::flatbuffers::vector(#buf, #at, #stride)
                                .unwrap_or(::ridl_rt::flatbuffers::Vector { len: 0, first: 0 });
                            ::core::array::from_fn(|__i| {
                                let __at = __v.element(__i, #stride);
                                #inner
                            })
                        }
                    }
                } else {
                    quote! {
                        {
                            let __v = ::ridl_rt::flatbuffers::vector(#buf, #at, #stride)
                                .unwrap_or(::ridl_rt::flatbuffers::Vector { len: 0, first: 0 });
                            let mut __out = ::std::vec::Vec::with_capacity(__v.len);
                            for __i in 0..__v.len {
                                let __at = __v.element(__i, #stride);
                                __out.push(#inner);
                            }
                            __out
                        }
                    }
                }
            }
            Wire::Map { entry, .. } => {
                let key = self.slot_decode_expr(&entry.slots[0], buf, &quote! { __t })?;
                let value = self.slot_decode_expr(&entry.slots[1], buf, &quote! { __t })?;
                quote! {
                    {
                        let __v = ::ridl_rt::flatbuffers::vector(#buf, #at, 4usize)
                            .unwrap_or(::ridl_rt::flatbuffers::Vector { len: 0, first: 0 });
                        let mut __out = ::std::vec::Vec::with_capacity(__v.len);
                        for __i in 0..__v.len {
                            let __t = ::ridl_rt::flatbuffers::follow(
                                #buf,
                                __v.element(__i, 4usize),
                            )
                            .unwrap_or(0usize);
                            __out.push((#key, #value));
                        }
                        __out
                    }
                }
            }
        })
    }

    // -----------------------------------------------------------------
    // Unions (ADR-0019 decisions 1 and 2)
    // -----------------------------------------------------------------

    /// A union's wrapper table: the discriminant at the implicit id 0 and the
    /// value at id 1.
    fn union_layout(&self) -> (u16, u16, usize, usize) {
        let (offsets, size, align) = place(&[1, 4]);
        (offsets[0], offsets[1], size, align)
    }

    fn union_items(
        &self,
        decl: &v1::Declaration,
        def: &v1::Union,
    ) -> Result<Vec<TokenStream>, GenerateError> {
        let owner = declared(decl.name.as_ref());
        if def.arms.is_empty() {
            return Err(GenerateError {
                message: format!("`{owner}` declares no arm, so it encodes no value"),
            });
        }
        let vis = vis_tokens(decl.visibility);
        let ty = ident(owner);
        let view = view_ident(owner);
        let allow_name = crate::allow_type_name(&view);
        let (disc_offset, value_offset, size, align) = self.union_layout();
        let disc_offset = Literal::u16_suffixed(disc_offset);
        let value_offset = Literal::u16_suffixed(value_offset);
        let size = Literal::usize_suffixed(size);
        let align = Literal::usize_suffixed(align);
        let wrapper_slots = Literal::u16_suffixed(
            u16::try_from(fb_projection::UNION_WRAPPER_VALUE_ID + 1).unwrap(),
        );

        let mut arms: Vec<UnionArm> = Vec::new();
        for arm in &def.arms {
            arms.push(self.union_arm(owner, arm)?);
        }

        let encode_name = encode_ident(owner);
        let verify_name = verify_ident(owner);
        let decode_name = decode_ident(owner);

        let mut encode_arms: Vec<TokenStream> = Vec::new();
        let mut verify_arms: Vec<TokenStream> = Vec::new();
        let mut decode_arms: Vec<TokenStream> = Vec::new();
        for arm in &arms {
            let variant = ident(&camel_case(&arm.name));
            let tag = Literal::u8_suffixed(arm.tag);
            let write = &arm.encode;
            encode_arms.push(quote! { #ty::#variant(__a) => (#tag, #write) });
            let check = &arm.verify;
            verify_arms.push(quote! { #tag => { #check } });
            let build = &arm.decode;
            decode_arms.push(quote! { #tag => #ty::#variant(#build) });
        }
        let fallback = {
            let first = &arms[0];
            let variant = ident(&camel_case(&first.name));
            let build = &first.decode;
            quote! { _ => #ty::#variant(#build) }
        };

        let union_malformed = quote! {
            ::core::result::Result::Err(::ridl_rt::payload::VerifyError::Structure(
                ::ridl_rt::payload::Malformed::Union,
            ))
        };

        let doc =
            format!(" A `{owner}` value in FlatBuffers bytes, read in place without copying it.");
        let value_doc = format!(
            " The value the bytes hold. A union's arms have no one view type, so this \
             decodes `{owner}` rather than borrowing it."
        );

        Ok(vec![
            quote! {
                #[doc = #doc]
                #[derive(Debug, Clone, Copy, PartialEq, Eq)]
                #[allow(deprecated)]
                #allow_name
                #vis struct #view<'a> {
                    // `pub(crate)`, not private: since driftsys/ridl#467 the codec of
                    // another package of this build names this view by a path and
                    // builds it with a struct literal, which needs both fields where
                    // it stands. One crate per build, so this adds nothing to the
                    // crate's public surface.
                    pub(crate) buf: &'a [::core::primitive::u8],
                    pub(crate) table: ::core::primitive::usize,
                }

                #[allow(deprecated)]
                impl<'a> ::ridl_rt::payload::View<'a> for #view<'a> {
                    fn bytes(&self) -> &'a [::core::primitive::u8] {
                        self.buf
                    }
                }

                #[allow(deprecated)]
                impl<'a> #view<'a> {
                    #[doc = #value_doc]
                    #vis fn value(&self) -> #ty {
                        #decode_name(self.buf, self.table)
                    }
                }
            },
            quote! {
                #[allow(deprecated, non_snake_case)]
                pub(crate) fn #encode_name(
                    value: &#ty,
                    builder: &mut ::ridl_rt::flatbuffers::Builder<'_>,
                ) -> ::core::result::Result<
                    ::ridl_rt::flatbuffers::Pos,
                    ::ridl_rt::payload::EncodeError,
                > {
                    let (__d, __v) = match value {
                        #(#encode_arms),*
                    };
                    let __fields = [
                        ::ridl_rt::flatbuffers::TableField {
                            slot: 0u16,
                            offset: #disc_offset,
                            value: ::ridl_rt::flatbuffers::Field::U8(__d),
                        },
                        ::ridl_rt::flatbuffers::TableField {
                            slot: 1u16,
                            offset: #value_offset,
                            value: ::ridl_rt::flatbuffers::Field::Offset(__v),
                        },
                    ];
                    builder.push_table(#size, #align, #wrapper_slots, &__fields)
                }
            },
            quote! {
                #[allow(deprecated, non_snake_case)]
                pub(crate) fn #verify_name(
                    buf: &[::core::primitive::u8],
                    table: ::core::primitive::usize,
                ) -> ::core::result::Result<(), ::ridl_rt::payload::VerifyError> {
                    let __dp = ::ridl_rt::flatbuffers::field(buf, table, 0u16, 1usize)
                        .map_err(::ridl_rt::payload::VerifyError::Structure)?;
                    let __vp = ::ridl_rt::flatbuffers::field(buf, table, 1u16, 4usize)
                        .map_err(::ridl_rt::payload::VerifyError::Structure)?;
                    let (__d, __value) = match (__dp, __vp) {
                        (
                            ::core::option::Option::Some(__d),
                            ::core::option::Option::Some(__value),
                        ) => (
                            ::ridl_rt::flatbuffers::read_u8(buf, __d)
                                .map_err(::ridl_rt::payload::VerifyError::Structure)?,
                            __value,
                        ),
                        // A discriminant with no value, or a value with no
                        // discriminant (design note D-5).
                        _ => return #union_malformed,
                    };
                    match __d {
                        #(#verify_arms)*
                        _ => return #union_malformed,
                    }
                    ::core::result::Result::Ok(())
                }
            },
            quote! {
                #[allow(deprecated, non_snake_case)]
                pub(crate) fn #decode_name(buf: &[::core::primitive::u8], table: ::core::primitive::usize) -> #ty {
                    let __d = ::ridl_rt::flatbuffers::field(buf, table, 0u16, 1usize)
                        .unwrap_or(::core::option::Option::None)
                        .map(|__p| ::ridl_rt::flatbuffers::read_u8(buf, __p).unwrap_or(0u8))
                        .unwrap_or(0u8);
                    let __value = ::ridl_rt::flatbuffers::field(buf, table, 1u16, 4usize)
                        .unwrap_or(::core::option::Option::None)
                        .unwrap_or(0usize);
                    match __d {
                        #(#decode_arms,)*
                        #fallback
                    }
                }
            },
        ])
    }

    /// The three bodies of one box table — the encode, the verify and the
    /// decode — for a value of `wire` held in `table`'s one slot.
    ///
    /// **One box, one implementation.** ADR-0019 decision 8 adopts decision 2's
    /// box idiom rather than minting a second shape, and this is where that is
    /// true of the code rather than only of the records: `union_arm`'s
    /// non-table branch and `root_box_items` both call it, and the slot, the
    /// vtable width, the inline placement and the rule for an absent value
    /// are written once. `table` is the layout the projection hands over —
    /// `union_arm_box_table` for an arm, `root_box_table` for a root — so the
    /// table this writes and the table `max_size` charges cannot be two
    /// different tables.
    ///
    /// `at` is the expression naming the box's own table offset. The two call
    /// sites differ in one thing and nothing else: a root table is already
    /// followed by the time `Payload::verify` reaches it, while an arm's sits
    /// behind the union's value offset and is followed first — which is what
    /// the caller passes in.
    fn box_bodies(
        &self,
        owner: &str,
        wire: &Wire,
        table: &fb_projection::TableLayout,
        value: &Operand,
        at: &TokenStream,
    ) -> Result<BoxBodies, GenerateError> {
        let [slot] = table.slots.as_slice() else {
            return Err(GenerateError {
                message: format!(
                    "the FlatBuffers projection describes a box table with {} slots, and a box \
                     holds exactly one value (ADR-0019 decisions 2 and 8)",
                    table.slots.len()
                ),
            });
        };
        let id = u16::try_from(slot.id).map_err(|_| GenerateError {
            message: format!(
                "the FlatBuffers projection puts a box table's value at id {}, which a vtable \
                 cannot carry",
                slot.id
            ),
        })?;
        let id_lit = Literal::u16_suffixed(id);
        let slots = Literal::u16_suffixed(u16::try_from(table.vtable_slots()).map_err(|_| {
            GenerateError {
                message: "a box table's vtable does not fit a u16".to_string(),
            }
        })?);

        let width = wire.inline_width();
        let (offsets, size, align) = place(&[width]);
        let offset = Literal::u16_suffixed(offsets[0]);
        let size = Literal::usize_suffixed(size);
        let align = Literal::usize_suffixed(align);
        let width_lit = Literal::usize_suffixed(width);

        let field = self.encode_field(owner, wire, value)?;
        let inner_verify = self.verify_at(owner, wire, &quote! { __p })?;
        let inner_decode = self.decode_expr(wire, &quote! { buf }, &quote! { __p })?;
        let absent_verify = verify_absent(wire);
        // An absent scalar or enum reads as the FlatBuffers default
        // (driftsys/ridl#472); a string or a bytes box has no default, and
        // `verify` has refused an absent one.
        let decode = match wire {
            Wire::Scalar(scalar) => scalar.read_or_default(
                &quote! { ::ridl_rt::flatbuffers::field(buf, #at, #id_lit, #width_lit) },
                &inner_decode,
            ),
            _ => quote! {
                {
                    let __p = ::ridl_rt::flatbuffers::field(buf, #at, #id_lit, #width_lit)
                        .unwrap_or(::core::option::Option::None)
                        .unwrap_or(0usize);
                    #inner_decode
                }
            },
        };

        Ok(BoxBodies {
            encode: quote! {
                {
                    let __box = [::ridl_rt::flatbuffers::TableField {
                        slot: #id_lit,
                        offset: #offset,
                        value: #field,
                    }];
                    builder.push_table(#size, #align, #slots, &__box)?
                }
            },
            // The box's one field is not optional. A buffer with no slot for
            // it holds the FlatBuffers default when that is a legal value of
            // the box's type, and no value at all when it is not
            // (driftsys/ridl#472).
            verify: verify_field(
                &quote! {
                    ::ridl_rt::flatbuffers::field(buf, #at, #id_lit, #width_lit)
                        .map_err(::ridl_rt::payload::VerifyError::Structure)?
                },
                &inner_verify,
                &absent_verify,
            ),
            decode,
        })
    }

    /// One arm's three bodies. A struct or a union arm is the referenced
    /// table itself; anything else is isolated in a box table with one value
    /// field (ADR-0019 decision 2).
    fn union_arm(&self, owner: &str, arm: &v1::Arm) -> Result<UnionArm, GenerateError> {
        let name = declared(arm.name.as_ref());
        let tag = u8::try_from(arm.ordinal).map_err(|_| GenerateError {
            message: format!(
                "`{owner}.{name}` has ordinal {}, and a FlatBuffers union discriminant is a ubyte",
                arm.ordinal
            ),
        })?;
        let reference = arm.r#type.as_ref().ok_or_else(|| GenerateError {
            message: format!("`{owner}.{name}` names no type"),
        })?;
        let wire = self.named_wire(reference)?;
        match &wire {
            Wire::Table(_) | Wire::Union(_) => Ok(UnionArm {
                name: name.to_string(),
                tag,
                encode: self.encode_pos(owner, &wire, &Operand::borrowed(quote! { __a }))?,
                verify: self.verify_at(owner, &wire, &quote! { __value })?,
                decode: self.decode_expr(&wire, &quote! { buf }, &quote! { __value })?,
            }),
            _ => {
                // The arm's box sits behind the union's value offset, so it is
                // followed before its one slot is read; a root's is already
                // followed (`root_box_items`). That is the only difference
                // between the two, and `box_bodies` writes everything else.
                let bodies = self.box_bodies(
                    owner,
                    &wire,
                    &fb_projection::union_arm_box_table(),
                    &Operand::borrowed(quote! { __a }),
                    &quote! { __t },
                )?;
                let verify = &bodies.verify;
                let decode = &bodies.decode;
                Ok(UnionArm {
                    name: name.to_string(),
                    tag,
                    encode: bodies.encode.clone(),
                    verify: quote! {
                        let __t = ::ridl_rt::flatbuffers::follow(buf, __value)
                            .map_err(::ridl_rt::payload::VerifyError::Structure)?;
                        #verify
                    },
                    decode: quote! {
                        {
                            let __t = ::ridl_rt::flatbuffers::follow(buf, __value)
                                .unwrap_or(0usize);
                            #decode
                        }
                    },
                })
            }
        }
    }

    // -----------------------------------------------------------------
    // The box root (ADR-0019 decision 8)
    // -----------------------------------------------------------------

    /// The view struct and the three functions for a declaration rooted in a
    /// box table: a named scalar, an enum or an enum set.
    ///
    /// A FlatBuffers root is a table, and each of these three kinds inlines to
    /// a bare scalar at a field position, so before ADR-0019 decision 8 none of
    /// them had a root and none of them carried a codec — which is what left
    /// the generated face on its `ReprC` placeholder (driftsys/ridl#470, closed
    /// by moving the face onto this codec). The
    /// box is `table <Name>Box { value: <resolved type> (id: 0); }`, the same
    /// table decision 2 gives a non-table union arm, so the three bodies are
    /// the same three [`Codec::union_arm`] writes for that arm — read at the
    /// root rather than behind a union's value offset, which is the one
    /// difference: the root table is already followed, so nothing here
    /// dereferences an offset first.
    ///
    /// The view hands back the value rather than a borrow: a box holds exactly
    /// one value and decoding it costs a read, so there is nothing a nested
    /// view would save.
    fn root_box_items(
        &self,
        decl: &v1::Declaration,
        index: u32,
    ) -> Result<Vec<TokenStream>, GenerateError> {
        let owner = declared(decl.name.as_ref());
        let _ = index;
        let wire = self.declaration_wire(decl, owner.to_string(), owner)?;
        let vis = vis_tokens(decl.visibility);
        let ty = ident(owner);
        let view = view_ident(owner);
        let allow_name = crate::allow_type_name(&view);
        let encode_name = encode_ident(owner);
        let verify_name = verify_ident(owner);
        let decode_name = decode_ident(owner);

        // The root table is already followed by the time `Payload::verify`
        // and `Payload::decode` reach it, so the box's one slot is read from
        // `table` directly. Everything else is `box_bodies`, shared with
        // decision 2's arm box.
        let bodies = self.box_bodies(
            owner,
            &wire,
            &fb_projection::root_box_table(),
            &Operand::borrowed(quote! { value }),
            &quote! { table },
        )?;
        let encode_body = &bodies.encode;
        let verify_body = &bodies.verify;
        let decode_body = &bodies.decode;

        let doc = format!(" A `{owner}` value in FlatBuffers bytes.");
        // A box holds one value, and `value()` hands it over rather than
        // borrowing it: for a scalar and an enum that is a read, and nothing
        // a nested view would save; for a string or a bytes backing it is an
        // allocation, where a struct field of the same type is borrowed in
        // place. The doc says which, since a caller in a hot path needs to
        // know.
        let value_doc = if matches!(wire, Wire::Text(_, _) | Wire::Bytes(_, _)) {
            format!(
                " The value the bytes hold. `{owner}` owns its bytes, so this allocates — \
                 unlike a struct field of the same type, which a view borrows in place."
            )
        } else {
            format!(
                " The value the bytes hold. `{owner}` is one value, so this decodes it rather \
                 than borrowing it, which costs one read."
            )
        };

        // The view's doc states what it is for its user. How the bytes are
        // laid out is an encoding internal and stays here: the buffer's root
        // is the box table ADR-0019 decision 8 gives this declaration, one
        // non-optional `value` field. A buffer carrying no slot for it holds
        // the FlatBuffers default, 0, when 0 is a legal value of this type,
        // and is `MissingRequired` when it is not.
        Ok(vec![
            quote! {
                #[doc = #doc]
                #[derive(Debug, Clone, Copy, PartialEq, Eq)]
                #[allow(deprecated)]
                #allow_name
                #vis struct #view<'a> {
                    // `pub(crate)`, not private: since driftsys/ridl#467 the codec of
                    // another package of this build names this view by a path and
                    // builds it with a struct literal, which needs both fields where
                    // it stands. One crate per build, so this adds nothing to the
                    // crate's public surface.
                    pub(crate) buf: &'a [::core::primitive::u8],
                    pub(crate) table: ::core::primitive::usize,
                }

                #[allow(deprecated)]
                impl<'a> ::ridl_rt::payload::View<'a> for #view<'a> {
                    fn bytes(&self) -> &'a [::core::primitive::u8] {
                        self.buf
                    }
                }

                #[allow(deprecated)]
                impl<'a> #view<'a> {
                    #[doc = #value_doc]
                    #vis fn value(&self) -> #ty {
                        #decode_name(self.buf, self.table)
                    }
                }
            },
            // Writes the value as its box table (ADR-0019 decision 8) and
            // returns its position. An internal: no doc.
            quote! {
                #[allow(deprecated, non_snake_case)]
                pub(crate) fn #encode_name(
                    value: &#ty,
                    builder: &mut ::ridl_rt::flatbuffers::Builder<'_>,
                ) -> ::core::result::Result<
                    ::ridl_rt::flatbuffers::Pos,
                    ::ridl_rt::payload::EncodeError,
                > {
                    ::core::result::Result::Ok(#encode_body)
                }
            },
            quote! {
                #[allow(deprecated, non_snake_case)]
                pub(crate) fn #verify_name(
                    buf: &[::core::primitive::u8],
                    table: ::core::primitive::usize,
                ) -> ::core::result::Result<(), ::ridl_rt::payload::VerifyError> {
                    #verify_body
                    ::core::result::Result::Ok(())
                }
            },
            quote! {
                #[allow(deprecated, non_snake_case)]
                pub(crate) fn #decode_name(buf: &[::core::primitive::u8], table: ::core::primitive::usize) -> #ty {
                    #decode_body
                }
            },
        ])
    }

    // -----------------------------------------------------------------
    // The Payload implementation
    // -----------------------------------------------------------------

    fn payload_impl(&self, root: &v1::FbRoot, owner: &str) -> Result<TokenStream, GenerateError> {
        let bound = match root.bound.as_ref() {
            Some(v1::fb_root::Bound::MaxSize(size)) => *size,
            _ => {
                return Err(GenerateError {
                    message: format!("`{owner}` has no finite FlatBuffers bound"),
                });
            }
        };
        let ty = ident(owner);
        let view = view_ident(owner);
        let encode = encode_ident(owner);
        let verify = verify_ident(owner);
        let decode = decode_ident(owner);
        let max = Literal::usize_suffixed(bound as usize);
        let align = Literal::usize_suffixed(BUFFER_ALIGN);
        let max_doc = format!(
            " The largest FlatBuffers buffer any legal `{owner}` encodes to: {bound} bytes."
        );

        Ok(quote! {
            #[allow(deprecated)]
            impl ::ridl_rt::payload::Payload<::ridl_rt::encoding::FlatBuffers> for #ty {
                // `ridl_ir::projection::flatbuffers::max_size` computed the
                // bound, which is the one implementation of it (design note
                // D-6): each table is charged its `soffset`, its inline
                // fields, its vtable and one alignment event per slot; a
                // string four bytes per declared character plus a
                // terminator; a collection its declared maximum. It is a
                // literal rather than an expression over the field types
                // because that slack is not expressible in Rust's type
                // system. The doc states the bound, not how it is computed.
                #[doc = #max_doc]
                const MAX_SIZE: ::core::primitive::usize = #max;

                type Buffer = [::core::primitive::u8; #max];

                const BUFFER: Self::Buffer = [0u8; #max];

                type View<'a> = #view<'a>;

                // The concrete view type, not `Self::View`: an enum value or
                // a union arm named `View` would make that path ambiguous
                // (rustc `ambiguous_associated_items`, deny by default).
                fn encode<'o>(
                    &self,
                    out: &'o mut [::core::primitive::u8],
                ) -> ::core::result::Result<
                    ::ridl_rt::payload::Encoded<'o, #view<'o>>,
                    ::ridl_rt::payload::EncodeError,
                > {
                    let mut builder = ::ridl_rt::flatbuffers::Builder::new(out);
                    let __root = #encode(self, &mut builder)?;
                    let bytes = builder.finish(__root, #align)?;
                    // The root offset of a buffer this encoder just wrote.
                    let table = ::ridl_rt::flatbuffers::root(bytes).unwrap_or(0usize);
                    ::core::result::Result::Ok(::ridl_rt::payload::Encoded {
                        bytes,
                        view: #view { buf: bytes, table },
                    })
                }

                // No length check: `verify` reads what the structure
                // references and ignores the bytes past it, so an older
                // reader accepts the longer buffer of a newer writer. The
                // size of a payload is refused by the transport, against
                // the interaction's limit (ADR-0030 decision 19).
                fn verify(
                    buf: &[::core::primitive::u8],
                ) -> ::core::result::Result<#view<'_>, ::ridl_rt::payload::VerifyError> {
                    let table = ::ridl_rt::flatbuffers::root(buf)
                        .map_err(::ridl_rt::payload::VerifyError::Structure)?;
                    #verify(buf, table)?;
                    ::core::result::Result::Ok(#view { buf, table })
                }

                fn decode(
                    r: ::ridl_rt::payload::Ref<'_, Self, ::ridl_rt::encoding::FlatBuffers>,
                ) -> Self {
                    let __view = r.view();
                    #decode(__view.buf, __view.table)
                }
            }
        })
    }
}

/// One box table's three generated bodies ([`Codec::box_bodies`]): the
/// expression that writes it, the statements that verify it, and the
/// expression that decodes it.
struct BoxBodies {
    encode: TokenStream,
    verify: TokenStream,
    decode: TokenStream,
}

/// One union arm's three generated bodies.
struct UnionArm {
    name: String,
    tag: u8,
    encode: TokenStream,
    verify: TokenStream,
    decode: TokenStream,
}

/// The element-count check for a collection, as the statement `verify` runs
/// after it has read the vector header.
///
/// A bound rustc can fold is not emitted: `__v.len < 0` is never true and
/// draws `unused_comparisons` in a consumer's build, which is the same rule
/// `crate::constraint_checks` follows for a length minimum of zero. A fixed
/// array is one equality instead of two comparisons, and it is what keeps
/// `decode`'s `[T; N]` from being built out of a vector of another length.
fn count_check(owner: &str, min: u64, max: u64) -> TokenStream {
    count_check_of(owner, min, max, quote! { __v.len })
}

/// [`count_check`] over `len`, the expression a verifier reads a
/// collection's element count from: the vector header's field here, a
/// counter the proto3 verifier keeps per repeated field.
pub(crate) fn count_check_of(owner: &str, min: u64, max: u64, len: TokenStream) -> TokenStream {
    let condition = count_condition(&Length::field(len), min, max);
    quote! {
        if #condition {
            return ::core::result::Result::Err(::ridl_rt::payload::VerifyError::Contract(
                ::ridl_rt::payload::Violation {
                    type_name: ::core::option::Option::Some(#owner),
                    rule: ::ridl_rt::payload::Rule::Length,
                },
            ));
        }
    }
}

/// The statement the encoder runs before it writes a bounded collection, as
/// the twin of [`count_check`]: the same declared bound, the same rule and the
/// same owner, so the encoder refuses what the verifier would refuse.
///
/// A bounded collection is a plain field of the generated type, so a value
/// longer than its declared bound is representable, and the encoder is where
/// it is refused (driftsys/ridl#829). The check runs before that collection's
/// own elements are written. It is not a promise about the whole output
/// buffer: a collection nested in a later field is reached after earlier
/// fields are written, so a refused encode may leave bytes behind. Every
/// caller of a generated `encode` discards the buffer when it returns an
/// error.
///
/// A list whose declared count is exact draws no check, because its Rust type
/// is `[T; N]`, whose length is `N` for every value, so the comparison is a
/// constant the sender cannot fail. That is a property of the emitted type and
/// not of the bound, so the caller decides it: a map is a
/// `Vec<(K, V)>` whatever its bound, so an exact count is as
/// representable as any other and is checked here. The verifier keeps its own
/// check for both shapes, because the bytes it reads carry a length of their
/// own. Shared with the proto3 codec, whose `encode` runs the same check
/// before it writes a collection.
pub(crate) fn encode_count_check(
    owner: &str,
    min: u64,
    max: u64,
    collection: &TokenStream,
) -> TokenStream {
    encode_length_check(owner, min, max, &Length::collection(collection))
}

/// Checks the length of an anonymous string or byte sequence before writing it.
/// Named scalars retain their constructor checks and explicit unchecked opt-out.
/// Shared with the proto3 codec, whose `encode` runs the same check before it
/// writes the same two shapes.
pub(crate) fn inline_length_check(
    owner: &str,
    anonymous: bool,
    scalar: Option<&v1::Scalar>,
    text: bool,
) -> TokenStream {
    let Some(constraint) = scalar
        .filter(|_| anonymous)
        .and_then(|sc| sc.constraint.as_ref())
    else {
        return TokenStream::new();
    };
    if constraint.len_min.is_none() && constraint.len_max.is_none() {
        return TokenStream::new();
    }
    let length = if text {
        Length::field(quote! { __s.chars().count() })
    } else {
        Length::collection(&quote! { __s })
    };
    encode_length_check(
        owner,
        constraint.len_min.unwrap_or(0),
        constraint.len_max.unwrap_or(u64::MAX),
        &length,
    )
}

fn encode_length_check(owner: &str, min: u64, max: u64, length: &Length) -> TokenStream {
    let condition = count_condition(length, min, max);
    quote! {
        if #condition {
            return ::core::result::Result::Err(::ridl_rt::payload::EncodeError::Contract(
                ::ridl_rt::payload::Violation {
                    type_name: ::core::option::Option::Some(#owner),
                    rule: ::ridl_rt::payload::Rule::Length,
                },
            ));
        }
    }
}

/// How a check site reads a collection's length.
struct Length {
    /// The number of elements.
    len: TokenStream,
    /// The test for "no elements", where the site has one. The encoder reads
    /// a Rust collection, where `len() < 1` is what `clippy::len_zero`
    /// refuses in a consumer's build; the verifier reads a field of the
    /// vector header, which has no such method.
    is_empty: Option<TokenStream>,
}

impl Length {
    /// A length read as a field, with no emptiness test.
    fn field(len: TokenStream) -> Self {
        Length {
            len,
            is_empty: None,
        }
    }

    /// The length of a Rust collection.
    fn collection(collection: &TokenStream) -> Self {
        Length {
            len: quote! { #collection.len() },
            is_empty: Some(quote! { #collection.is_empty() }),
        }
    }
}

/// The condition under which a collection of that length breaks its declared
/// bound. The one place the comparisons are written, so the encoder and the
/// verifier cannot drift apart.
fn count_condition(length: &Length, min: u64, max: u64) -> TokenStream {
    let len = &length.len;
    let high = Literal::usize_suffixed(max as usize);
    if min == max {
        return quote! { #len != #high };
    }
    if min == 0 {
        return quote! { #len > #high };
    }
    let low = Literal::usize_suffixed(min as usize);
    let below = match (min, length.is_empty.as_ref()) {
        (1, Some(is_empty)) => quote! { #is_empty },
        _ => quote! { #len < #low },
    };
    quote! { #below || #len > #high }
}

fn scalar_repr(named: Option<NamedScalar>, backing: ScalarBacking) -> Repr {
    match named {
        Some(named) => Repr::Named(named),
        None => match backing {
            ScalarBacking::Boolean => Repr::Bool,
            ScalarBacking::Integer => Repr::Int,
            _ => Repr::Float,
        },
    }
}

/// The FlatBuffers scalar one typl integer width writes as
/// (typl Appendix D).
fn int_prim(width: i32) -> Option<Prim> {
    match v1::IntWidth::try_from(width).ok()? {
        v1::IntWidth::U8 => Some(Prim::U8),
        v1::IntWidth::I8 => Some(Prim::I8),
        v1::IntWidth::U16 => Some(Prim::U16),
        v1::IntWidth::I16 => Some(Prim::I16),
        v1::IntWidth::U32 => Some(Prim::U32),
        v1::IntWidth::I32 => Some(Prim::I32),
        v1::IntWidth::U64 => Some(Prim::U64),
        v1::IntWidth::I64 => Some(Prim::I64),
        v1::IntWidth::Unspecified => None,
    }
}
