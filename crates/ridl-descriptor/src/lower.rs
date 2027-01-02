//! IR → catalog descriptor (spec D-4, D-6, D-9). One lowering writes the
//! whole file; the toolchain version stamped in it is this crate's. The
//! numbers and the retired list are the IR's
//! (`docs/design/catalog-descriptor.md`, the section "What a catalog
//! contains").

use std::collections::BTreeMap;
use std::fmt;

use ridl_ir::catalog_hash::CompatibleHashes;
use ridl_ir::codegen::request_shape;
use ridl_ir::projection::size::{self, Ctx, PayloadShape, SizeState, size_state};
use ridl_ir::v2::{
    Constraint, Decl, FieldType, InstanceSlot, Package, Param, PrimitiveType, ReturnType,
    StreamType, decl, field_type, return_type, stream_type, unit_retired,
};

use crate::hash::catalog_hash;
use crate::number::{ZeroNumber, first_zero, unit_rows};
use crate::{
    Catalog, EarlierCatalog, Encoding, Interface, Kind, MaxSize, Member, NestedOf, Payload,
    RetiredInterface, SCHEMA_VERSION, SizeStateTag, StreamForm, StreamPayload, Timing, TimingMode,
    UnboundedCause,
};

/// Every encoding the size table has a column for, in `Encoding` order.
const COLUMNS: [size::Encoding; 3] = [
    size::Encoding::Proto3,
    size::Encoding::FlatBuffers,
    size::Encoding::Podbuf,
];

/// Why a checked package could not be lowered: a defect upstream, not data.
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub enum LowerError {
    /// An interface shape, or an instance of a nested member, whose IR number
    /// is 0 (`ridl-sem` numbers every shape and every instance of a checked
    /// package, so this is an internal error).
    ZeroNumber(String),
    /// A fixed member of a checked package has no payload; `ridl-sem` gives
    /// every fixed member one, so this is an internal error.
    MissingFixedPayload { interface: String, member: String },
    /// A declaration in an interface body has no kind; `ridl-sem` sets the
    /// kind of every declaration, so this is an internal error.
    MissingKind {
        interface: String,
        declaration: String,
    },
    /// A nested member whose interface is not declared in the package the
    /// reference names; `ridl-sem` resolves every nested member of a checked
    /// package, so this is an internal error.
    MissingNestedTarget { interface: String, member: String },
}

impl fmt::Display for LowerError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::ZeroNumber(name) => write!(f, "internal error: interface `{name}` has no number"),
            Self::MissingFixedPayload { interface, member } => write!(
                f,
                "internal error: fixed member `{member}` of interface `{interface}` has no payload"
            ),
            Self::MissingKind {
                interface,
                declaration,
            } => write!(
                f,
                "internal error: declaration `{declaration}` of interface `{interface}` has no kind"
            ),
            Self::MissingNestedTarget { interface, member } => write!(
                f,
                "internal error: nested member `{member}` of interface `{interface}` names no interface"
            ),
        }
    }
}

impl std::error::Error for LowerError {}

impl From<ZeroNumber> for LowerError {
    fn from(err: ZeroNumber) -> Self {
        Self::ZeroNumber(err.0)
    }
}

/// Lowers the catalog of `unit` to the finished descriptor bytes.
/// `packages` is every checked package of the build, plus `ridl.std` when a
/// package references it; name resolution and the hash closure search it. The
/// unit's own packages are those with `unit_of(package) == unit`, and a
/// package named twice is read once. The descriptor is named `unit`; its
/// interfaces are every shape of the unit's packages under the shape's
/// catalog name, and every instance of a nested member of those shapes under
/// its row name ([`Package::instance_row_name`]), all in one (number, name)
/// order. An instance row holds the members and the reserved ordinals of the
/// nested interface, and its `nested_in` names the outer interface, the
/// member and the index; the outer row lists no member at the nested
/// member's ordinal. Its `retired` list is the unit's
/// (`ridl_ir::v2::unit_retired`). Its `compatible` list is `compatible`,
/// written in the order given: the catalog hashes of the earlier catalogs
/// this one is compatible with. The list is not hashed, so it does not
/// change the descriptor's `hash`.
pub fn lower(
    unit: &str,
    packages: &[&Package],
    compatible: &[[u8; 32]],
) -> Result<Vec<u8>, LowerError> {
    lower_with_history(unit, packages, &CompatibleHashes::of_catalogs(compatible))
}

/// [`lower`], and also each interface's own list of earlier hashes, written in
/// the order given. An interface with no earlier hash, and an instance of a
/// nested member, has no list. No hash covers these lists.
pub fn lower_with_history(
    unit: &str,
    packages: &[&Package],
    compatible: &CompatibleHashes,
) -> Result<Vec<u8>, LowerError> {
    let rows = unit_rows(unit, packages);
    // Validates every number before any member is lowered.
    first_zero(&rows)?;
    let hash = catalog_hash(unit, packages);

    // The body of each row: the shape's interface and package, or for an
    // instance the nested interface and the package that declares it.
    let bodies = rows
        .iter()
        .map(|row| match &row.instance {
            None => Ok((row.shape.interface, row.package)),
            Some(slot) => nested_target(slot, row.package, packages).ok_or_else(|| {
                LowerError::MissingNestedTarget {
                    interface: row.package.catalog_name(&row.shape),
                    member: slot.member.name.clone(),
                }
            }),
        })
        .collect::<Result<Vec<_>, _>>()?;

    // One sizing context per package. A body is sized against the context
    // of the package that declares it, so a bare type name resolves where
    // the body was written.
    let mut contexts: BTreeMap<&str, Ctx<'_>> = BTreeMap::new();
    for (_, package) in &bodies {
        contexts
            .entry(package.name.as_str())
            .or_insert_with(|| Ctx::new(package, packages));
    }

    let hasher = ridl_ir::catalog_hash::InterfaceHasher::new(unit, packages);
    let interfaces = rows
        .into_iter()
        .zip(bodies)
        .map(|(row, (body, package))| {
            let ctx = &contexts[package.name.as_str()];
            let members = body
                .interactions
                .iter()
                .filter_map(|decl| member_of(decl, &row.name, ctx).transpose())
                .collect::<Result<_, _>>()?;
            let nested_in = row.instance.map(|slot| {
                Box::new(NestedOf {
                    outer: slot.shape.interface.number,
                    member: slot.member.name.clone(),
                    index: slot.index,
                })
            });
            let earlier = match nested_in {
                None => compatible.interface(row.number),
                Some(_) => &[],
            };
            Ok(Interface {
                name: row.name,
                number: row.number,
                provisional: row.provisional,
                members,
                reserved_ordinals: body
                    .interactions
                    .iter()
                    .filter(|decl| matches!(decl.kind, Some(decl::Kind::ReservedSlot(_))))
                    .map(|decl| decl.ordinal)
                    .collect(),
                hash: nested_in
                    .is_none()
                    .then(|| hasher.hash(row.package, &row.shape).to_vec()),
                compatible: (!earlier.is_empty()).then(|| earlier_hashes(earlier)),
                nested_in,
            })
        })
        .collect::<Result<_, LowerError>>()?;

    let catalog = Catalog {
        version: SCHEMA_VERSION,
        name: unit.to_owned(),
        hash: hash.to_vec(),
        toolchain: env!("CARGO_PKG_VERSION").to_owned(),
        interfaces,
        retired: unit_retired(unit, packages)
            .into_iter()
            .map(|entry| RetiredInterface {
                name: entry.name,
                number: entry.number,
            })
            .collect(),
        compatible: Some(earlier_hashes(&compatible.catalogs)),
    };
    Ok(crate::finish(&catalog))
}

fn earlier_hashes(hashes: &[[u8; 32]]) -> Vec<EarlierCatalog> {
    hashes
        .iter()
        .map(|hash| EarlierCatalog {
            hash: hash.to_vec(),
        })
        .collect()
}

/// The nested interface of `slot` and the package that declares it: a
/// qualified reference (`ui.Widget`) names an interface of the package its
/// prefix names among `packages`, a bare one an interface of `home`, the
/// package of the outer shape. `None` when no such interface is declared.
fn nested_target<'a>(
    slot: &InstanceSlot<'a>,
    home: &'a Package,
    packages: &[&'a Package],
) -> Option<(&'a ridl_ir::v2::Interface, &'a Package)> {
    let Some(decl::Kind::NestedMember(nested)) = slot.member.kind.as_ref() else {
        return None;
    };
    let (package, name) = match nested.interface_ref.rsplit_once('.') {
        Some((prefix, name)) => (
            *packages.iter().find(|package| package.name == prefix)?,
            name,
        ),
        None => (home, nested.interface_ref.as_str()),
    };
    package
        .interfaces
        .iter()
        .find(|interface| interface.name == name)
        .map(|interface| (interface, package))
}

/// Returns an error for a declaration with no kind; `ridl-sem` always sets
/// the kind.
fn member_of(decl: &Decl, interface: &str, ctx: &Ctx<'_>) -> Result<Option<Member>, LowerError> {
    let Some(kind) = decl.kind.as_ref() else {
        return Err(LowerError::MissingKind {
            interface: interface.to_owned(),
            declaration: decl.name.clone(),
        });
    };
    let mut streams = Vec::new();
    let (kind, payloads, timing) = match kind {
        decl::Kind::SignalDef(def) => (
            Kind::Signal,
            vec![payload(
                "value",
                def.payload.clone(),
                &PayloadShape::Named(&def.payload),
                ctx,
            )],
            def.timing.as_ref(),
        ),
        decl::Kind::EventDef(def) => (
            Kind::Event,
            vec![payload(
                "occurrence",
                def.payload.clone(),
                &PayloadShape::Named(&def.payload),
                ctx,
            )],
            def.timing.as_ref(),
        ),
        decl::Kind::CommandDef(def) => {
            streams = streams_of(&def.params, None, ctx);
            (
                Kind::Command,
                vec![request(&def.params, ctx)],
                def.timing.as_ref(),
            )
        }
        decl::Kind::QueryDef(def) => {
            streams = streams_of(&def.params, def.return_type.as_ref(), ctx);
            let mut payloads = vec![request(&def.params, ctx)];
            if let Some(ret) = &def.return_type {
                payloads.push(response(ret, ctx));
            }
            (Kind::Query, payloads, def.timing.as_ref())
        }
        decl::Kind::FixedDef(def) => {
            let ty = def
                .payload
                .as_ref()
                .ok_or_else(|| LowerError::MissingFixedPayload {
                    interface: interface.to_owned(),
                    member: decl.name.clone(),
                })?;
            (
                Kind::Fixed,
                vec![payload("value", spell(ty), &PayloadShape::Field(ty), ctx)],
                None,
            )
        }
        // A reserved slot is listed under `reserved_ordinals`; a nested
        // member is no interaction of its interface: each of its instances
        // is a row of its own (see `lower`); a type declaration never sits
        // in an interface body.
        decl::Kind::ReservedSlot(_)
        | decl::Kind::NestedMember(_)
        | decl::Kind::TypeDef(_)
        | decl::Kind::ConstDef(_)
        | decl::Kind::StructDef(_)
        | decl::Kind::EnumDef(_)
        | decl::Kind::EnumSetDef(_)
        | decl::Kind::UnionDef(_) => return Ok(None),
    };
    Ok(Some(Member {
        name: decl.name.clone(),
        ordinal: decl.ordinal,
        kind,
        payloads,
        timing: timing.map(|t| {
            Box::new(Timing {
                mode: match ridl_ir::v2::TimingMode::try_from(t.mode) {
                    Ok(ridl_ir::v2::TimingMode::StrictPeriodic) => TimingMode::StrictPeriodic,
                    Ok(ridl_ir::v2::TimingMode::Range) => TimingMode::Range,
                    _ => TimingMode::Unspecified,
                },
                min_us: t.min_us.clone(),
                max_us: t.max_us.clone(),
            })
        }),
        limit: decl.limit,
        streams: Some(streams),
    }))
}

/// The request payload, over the parameters that are not streams (a stream
/// is listed in `Member.streams`): one such parameter is spelled as its type,
/// zero or several as `(a: T, b: U)`; only one named parameter is sized
/// (`docs/design/catalog-descriptor.md`, the section "The size states").
/// Which parameters are the request is the rule of
/// [`ridl_ir::codegen::request_shape`].
fn request(params: &[Param], ctx: &Ctx<'_>) -> Payload {
    let requested: Vec<&Param> = params
        .iter()
        .filter(|p| p.r#type.as_ref().and_then(stream).is_none())
        .collect();
    let name = match requested.as_slice() {
        [single] => single.r#type.as_ref().map(spell).unwrap_or_default(),
        _ => format!(
            "({})",
            requested
                .iter()
                .map(|p| format!(
                    "{}: {}",
                    p.name,
                    p.r#type.as_ref().map(spell).unwrap_or_default()
                ))
                .collect::<Vec<_>>()
                .join(", ")
        ),
    };
    // With no induced struct given, the shape is the one named non-stream
    // parameter, or the parameter list, which sizes only a single named
    // parameter: the request of zero or several parameters keeps no row.
    payload("request", name, &request_shape(params, None), ctx)
}

/// The stream a field type is, if it is one.
fn stream(ty: &FieldType) -> Option<&StreamType> {
    match &ty.kind {
        Some(field_type::Kind::Stream(stream)) => Some(stream),
        _ => None,
    }
}

/// The streams of a call, in ascending number: the reply stream of a query
/// as number 0, then each stream parameter, numbered from 1 in declaration
/// order and counting only the stream parameters.
fn streams_of(params: &[Param], ret: Option<&ReturnType>, ctx: &Ctx<'_>) -> Vec<StreamPayload> {
    let reply = ret.and_then(|ret| match &ret.kind {
        Some(return_type::Kind::Value(ty)) => stream(ty),
        _ => None,
    });
    let mut entries = Vec::new();
    if let Some(reply) = reply {
        entries.extend(stream_entry(0, reply, ctx));
    }
    let parameters = params
        .iter()
        .filter_map(|p| p.r#type.as_ref().and_then(stream));
    // `StreamNo` is a byte: a stream parameter past the 255th has no number.
    for (no, parameter) in (1..=u8::MAX).zip(parameters) {
        entries.extend(stream_entry(no, parameter, ctx));
    }
    entries
}

/// One stream entry: a named element carries its qualified name and the rows
/// a payload of that type has; `<bytes>` and `<string>` carry neither. A
/// stream of another primitive is not an entry, as in the codegen model.
fn stream_entry(no: u8, stream: &StreamType, ctx: &Ctx<'_>) -> Option<StreamPayload> {
    match stream.element.as_ref()? {
        stream_type::Element::Named(reference) => {
            let home = ctx.packages().package;
            let element = match ctx.resolve(home, reference) {
                Some((decl, declaring)) => format!("{}.{}", declaring.name, decl.name),
                None => reference.clone(),
            };
            Some(StreamPayload {
                no,
                form: StreamForm::Elements,
                element: Some(element),
                max_sizes: max_sizes(&PayloadShape::Named(reference), ctx),
            })
        }
        stream_type::Element::Primitive(primitive) => {
            let form = match PrimitiveType::try_from(*primitive).ok()? {
                PrimitiveType::Bytes => StreamForm::Bytes,
                PrimitiveType::String => StreamForm::Text,
                _ => return None,
            };
            Some(StreamPayload {
                no,
                form,
                element: None,
                max_sizes: Vec::new(),
            })
        }
    }
}

fn response(ret: &ReturnType, ctx: &Ctx<'_>) -> Payload {
    let name = match &ret.kind {
        Some(return_type::Kind::Value(ty)) => spell(ty),
        Some(return_type::Kind::Fallible(f)) => format!("{} | {}", f.ok, f.err),
        None => String::new(),
    };
    payload("response", name, &PayloadShape::Return(ret), ctx)
}

/// One row per encoding that has a state; no row for an encoding whose state
/// is absent, which is every encoding of a payload that is not one named type
/// (`docs/design/catalog-descriptor.md`, the section "The size states").
fn payload(role: &str, type_name: String, shape: &PayloadShape<'_>, ctx: &Ctx<'_>) -> Payload {
    Payload {
        role: role.to_owned(),
        type_name,
        max_sizes: max_sizes(shape, ctx),
    }
}

/// The rows of `shape`: one per encoding that has a state.
fn max_sizes(shape: &PayloadShape<'_>, ctx: &Ctx<'_>) -> Vec<MaxSize> {
    COLUMNS
        .iter()
        .filter_map(|&encoding| {
            row(
                encoding,
                size_state(ctx.packages().package, shape, ctx, encoding),
            )
        })
        .collect()
}

/// The row for one state, or none when the state is absent: the descriptor
/// carries the two states it has a schema for, and a reader takes a missing
/// row as "this toolchain states no size".
fn row(encoding: size::Encoding, state: SizeState) -> Option<MaxSize> {
    let encoding = match encoding {
        size::Encoding::Proto3 => Encoding::Proto3,
        size::Encoding::FlatBuffers => Encoding::FlatBuffers,
        size::Encoding::Podbuf => Encoding::Podbuf,
    };
    match state {
        SizeState::Bounded(bytes) => Some(MaxSize {
            encoding,
            bytes,
            state: SizeStateTag::Bounded,
            cause: UnboundedCause::Unspecified,
        }),
        SizeState::Unbounded(cause) => Some(MaxSize {
            encoding,
            bytes: 0,
            state: SizeStateTag::Unbounded,
            cause: unbounded_cause(cause),
        }),
        SizeState::Absent(_) => None,
    }
}

/// The schema's enum mirrors the sizer's, member for member.
fn unbounded_cause(cause: size::UnboundedCause) -> UnboundedCause {
    match cause {
        size::UnboundedCause::Member => UnboundedCause::Member,
        size::UnboundedCause::Untyped => UnboundedCause::Untyped,
        size::UnboundedCause::Layout => UnboundedCause::Layout,
        size::UnboundedCause::Aggregate => UnboundedCause::Aggregate,
        size::UnboundedCause::Exempt => UnboundedCause::Exempt,
        size::UnboundedCause::Unspecified => UnboundedCause::Unspecified,
    }
}

/// A type spelled for the descriptor's `type_name`, in the typl syntax over the
/// IR's canonical values, which are not the source's literals: the canonical
/// name when there is one, the structural form otherwise — a tuple
/// `(a: T, b: U)` (typl §11), an exact-length array `[T; N]`, a bounded array
/// `[T; min..max]`, a map `[K: V; min..max]` (typl §12, in `ridl-fmt`'s
/// spacing), an inline scalar as its backing and constraint, such as
/// `km/h [0..250 step 0.5]` (typl §5.1-§5.4), and a stream `<T>`
/// (ridl §12). An optional type carries the `?` suffix (typl §7.1).
fn spell(ty: &FieldType) -> String {
    let base = match &ty.kind {
        Some(field_type::Kind::Named(name)) => name.clone(),
        Some(field_type::Kind::Primitive(p)) => spell_primitive(*p),
        Some(field_type::Kind::InlineScalar(def)) => {
            let backing = match def.backing.as_ref().and_then(|b| b.kind.as_ref()) {
                Some(ridl_ir::v2::backing::Kind::Primitive(p)) => spell_primitive(*p),
                Some(ridl_ir::v2::backing::Kind::Unit(unit)) => unit.clone(),
                None => String::new(),
            };
            match def.constraint.as_ref().map(spell_constraint) {
                Some(constraint) if !constraint.is_empty() => format!("{backing} {constraint}"),
                _ => backing,
            }
        }
        Some(field_type::Kind::Tuple(tuple)) => format!(
            "({})",
            tuple
                .fields
                .iter()
                .map(|f| format!(
                    "{}: {}",
                    f.name,
                    f.r#type.as_ref().map(spell).unwrap_or_default()
                ))
                .collect::<Vec<_>>()
                .join(", ")
        ),
        Some(field_type::Kind::Array(array)) => format!(
            "[{}; {}]",
            array.element.as_deref().map(spell).unwrap_or_default(),
            spell_bound(array.min, array.max)
        ),
        Some(field_type::Kind::Map(map)) => format!(
            "[{}: {}; {}..{}]",
            map.key.as_deref().map(spell).unwrap_or_default(),
            map.value.as_deref().map(spell).unwrap_or_default(),
            map.min,
            map.max
        ),
        Some(field_type::Kind::Stream(stream)) => format!("<{}>", spell_stream(stream)),
        None => String::new(),
    };
    if ty.optional {
        format!("{base}?")
    } else {
        base
    }
}

/// An array's bound: `N` when the length is exact (`min == max`, as the IR
/// lowers `[T; N]`), `min..max` otherwise (typl §12.3).
fn spell_bound(min: u64, max: u64) -> String {
    if min == max {
        min.to_string()
    } else {
        format!("{min}..{max}")
    }
}

/// An inline scalar's constraint in the typl syntax, over the IR's canonical
/// values: a range
/// `[min..max step s]` with an absent bound left empty (typl §5.5), or a
/// length `[N]` or `[min..max]` (typl §5.3, §5.4), followed inside the
/// brackets by `match` and the regex constant's name or the regex literal,
/// which the IR keeps with its `/` delimiters. Empty when the constraint
/// states nothing. `match` is the earlier spelling of the keyword `matches`
/// (typl §17.7); the descriptor text keeps it.
fn spell_constraint(constraint: &Constraint) -> String {
    let mut parts = Vec::new();
    if constraint.min.is_some() || constraint.max.is_some() {
        let mut range = format!(
            "{}..{}",
            constraint.min.as_deref().unwrap_or_default(),
            constraint.max.as_deref().unwrap_or_default()
        );
        if let Some(step) = &constraint.step {
            range.push_str(&format!(" step {step}"));
        }
        parts.push(range);
    } else if constraint.len_min.is_some() || constraint.len_max.is_some() {
        parts.push(spell_bound(
            constraint.len_min.unwrap_or(0),
            constraint.len_max.unwrap_or(0),
        ));
    }
    for clause in ridl_ir::pattern::ir_match_clauses(constraint).clauses {
        if let Some(name) = clause.pattern_const {
            parts.push(format!("match {name}"));
        } else if let Some(pattern) = clause.pattern {
            parts.push(format!("match {pattern}"));
        }
    }
    if parts.is_empty() {
        String::new()
    } else {
        format!("[{}]", parts.join(" "))
    }
}

fn spell_stream(stream: &StreamType) -> String {
    match &stream.element {
        Some(stream_type::Element::Named(name)) => name.clone(),
        Some(stream_type::Element::Primitive(p)) => spell_primitive(*p),
        None => String::new(),
    }
}

fn spell_primitive(primitive: i32) -> String {
    match PrimitiveType::try_from(primitive) {
        Ok(PrimitiveType::Boolean) => "boolean",
        Ok(PrimitiveType::Integer) => "integer",
        Ok(PrimitiveType::Float) => "float",
        Ok(PrimitiveType::String) => "string",
        Ok(PrimitiveType::Bytes) => "bytes",
        _ => "",
    }
    .to_owned()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_sizer_cause_maps_to_its_schema_member() {
        // The schema's enum and the sizer's are written apart, so a member
        // added to one and not to the other is caught here.
        for (sizer, schema) in [
            (size::UnboundedCause::Member, UnboundedCause::Member),
            (size::UnboundedCause::Untyped, UnboundedCause::Untyped),
            (size::UnboundedCause::Layout, UnboundedCause::Layout),
            (size::UnboundedCause::Aggregate, UnboundedCause::Aggregate),
            (size::UnboundedCause::Exempt, UnboundedCause::Exempt),
            (
                size::UnboundedCause::Unspecified,
                UnboundedCause::Unspecified,
            ),
        ] {
            assert_eq!(unbounded_cause(sizer), schema, "{sizer:?}");
        }
    }

    #[test]
    fn an_absent_state_writes_no_row() {
        assert_eq!(
            row(
                size::Encoding::Proto3,
                SizeState::Absent(size::AbsentCause::NoMessage)
            ),
            None
        );
        assert_eq!(
            row(size::Encoding::Proto3, SizeState::Bounded(7)),
            Some(MaxSize {
                encoding: Encoding::Proto3,
                bytes: 7,
                state: SizeStateTag::Bounded,
                cause: UnboundedCause::Unspecified,
            })
        );
    }
}

#[cfg(test)]
mod match_clause_tests {
    //! Checks that descriptor spelling includes every string constraint clause.
    use super::*;

    #[test]
    fn match_clauses_render_every_clause_in_order() {
        let c = Constraint {
            len_min: Some(0),
            len_max: Some(8),
            matches: vec![
                ridl_ir::v2::Match {
                    pattern: Some("/a/".into()),
                    pattern_const: None,
                },
                ridl_ir::v2::Match {
                    pattern: Some("/b/".into()),
                    pattern_const: Some("P".into()),
                },
            ],
            ..Default::default()
        };
        assert_eq!(spell_constraint(&c), "[0..8 match /a/ match P]");
    }
}
