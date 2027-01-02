//! IR v2 package to a proto3 schema (ADR-0013 decision 2).
//!
//! A **wire backend** in the sense ADR-0013 decision 1 gives the term: the
//! target describes bytes in transit, so the emit ceiling is two tiers — the
//! typl surface, interaction-induced product payloads, and the interaction
//! identity table — and nothing above them.
//! No `service` block, no call face, no value store.
//!
//! Text is written directly rather than through a `FileDescriptorProto`. The
//! constraint information typl carries and proto3
//! cannot represent — units, ranges, steps — is emitted as comments, which a
//! descriptor would have addressed by index path through `SourceCodeInfo`.
//!
//! A cross-package reference resolves against `others` — every other package
//! [`generate_with`] was given — because how it is emitted depends on what it
//! names, not on which package it is in: a named scalar or an enum set
//! **inlines**, local or foreign, the same as a same-package one, because
//! neither is ever a declaration a field names, so no field needs another
//! file's import for one (design §3.1, §3.2). Each does get a root message
//! `<Name>Box` in its own package's file, and so does an enum, so that a
//! payload of one has a message a codec can encode ([`emit_root_boxes`]); no
//! field ever names a box. `ridl.std` is not a special case: all 21 of its
//! members are named scalars (typl reference Appendix A), so every one of
//! them inlines through this same path — it never needs an `import` and
//! never needs a protobuf well-known-type mapping. A struct, enum or union
//! reference is the one case that does need one: it is the message or `enum`
//! it becomes, qualified `pkg.Name` when foreign, with `import "pkg.proto";`
//! naming the file that package projects to (matching the artifact naming
//! the TypeScript backend already relies on). A reference `others` cannot
//! resolve is refused, rather than emitted as a name `protoc` would then
//! fail to resolve.

use ridl_ir::codegen::proto3_names::{self, Site};
use ridl_ir::codegen::{self, v1, wire};
use ridl_ir::projection::proto3::{self, PROTO_MAX_FIELD_NUMBER, PROTO_RESERVED};
use ridl_ir::v2;
use std::collections::{BTreeSet, HashSet};

mod contract;

pub use contract::Backend;

#[cfg(test)]
mod tests;

/// The generated proto3 schema for one package.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Generated {
    pub proto_source: String,
}

/// A failure to generate a schema from a package.
///
/// Carried as a value so codegen stays total: no stage in the pipeline panics
/// (ADR-0004 section 5).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GenerateError {
    pub message: String,
}

/// Generates the proto3 schema for `package`, with no other package
/// available to resolve a cross-package reference against. Equivalent to
/// `generate_with(package, &[])` — a convenience for a package with no
/// cross-package reference, and for a caller that does not need to resolve
/// one.
pub fn generate(package: &v2::Package) -> Result<Generated, GenerateError> {
    generate_with(package, &[])
}

/// Generates the proto3 schema for `package`, resolving a cross-package
/// reference against `others` — every other package `package` might
/// reference. `others` need not be exhaustive over the workspace: only a
/// package `package` actually names must be present, and any of its own
/// unrelated declarations are simply never looked at.
///
/// The import block is collected into a `BTreeSet<String>` so its order is
/// deterministic — ADR-0016 decision 6's determinism property covers the
/// whole emission, not only the numbers — and is written after `package
/// ...;` and before the first declaration, which is why the declarations are
/// rendered into `body` first: the set is not complete until that walk has
/// run. It gains an entry only where [`named_field_type`] resolves a foreign
/// struct, enum or union reference — never for a foreign named scalar or
/// enum set, which inline instead of importing (see the module
/// documentation).
pub fn generate_with(
    package: &v2::Package,
    others: &[&v2::Package],
) -> Result<Generated, GenerateError> {
    generate_model(package, others, &codegen::lower(package, others))
}

pub(crate) fn generate_model(
    package: &v2::Package,
    others: &[&v2::Package],
    model: &v1::Model,
) -> Result<Generated, GenerateError> {
    let original_count = package.decls.len();
    let package = wire::with_interaction_tuples(package, model, wire::Schema::Proto3)
        .map_err(|message| GenerateError { message })?;
    let packages = Packages {
        package: &package,
        others,
    };
    let mut imports: BTreeSet<String> = BTreeSet::new();
    let names = Names(proto3_names::refusal(model));

    let mut body = String::new();
    emit_messages(&mut body, packages, &names, &mut imports, original_count)?;
    emit_identity_tables(&mut body, &package, &names)?;
    names.finish()?;

    let mut out = String::new();
    out.push_str("syntax = \"proto3\";\n\n");
    out.push_str(&format!("package {};\n", package.name));
    for import in &imports {
        out.push_str(&format!("import \"{import}\";\n"));
    }
    out.push_str(&body);
    Ok(Generated { proto_source: out })
}

/// The package being generated, plus every other package it might
/// cross-reference — both read-only for the whole declaration walk, so they
/// travel together as one bundle rather than as two positional parameters
/// repeated at every call site (see the module documentation for how a
/// cross-package reference is resolved against `others`).
#[derive(Clone, Copy)]
struct Packages<'a> {
    package: &'a v2::Package,
    others: &'a [&'a v2::Package],
}

/// The name collisions of the package, from
/// [`proto3_names::refusal`], raised when the walk of this emitter reaches
/// the point that claims the name, so that this refusal and the emitter's own
/// are reported in the order of the walk. The collision rules themselves are
/// in `ridl-ir`, which the Rust proto3 codec reads too.
///
/// Field numbers, the third proto3 symbol space, are
/// [`check_field_number`]'s.
struct Names(Option<proto3_names::Refusal>);

impl Names {
    fn at(&self, site: Site) -> Result<(), GenerateError> {
        match &self.0 {
            Some(refusal) if refusal.at == site => Err(GenerateError {
                message: refusal.message.clone(),
            }),
            _ => Ok(()),
        }
    }

    /// Called after the last walk. A collision whose site no walk reached is
    /// still a collision, so the package is refused with it rather than
    /// written.
    fn finish(self) -> Result<(), GenerateError> {
        match self.0 {
            Some(refusal) => Err(GenerateError {
                message: refusal.message,
            }),
            None => Ok(()),
        }
    }
}

/// Rejects an ordinal proto cannot carry, making ADR-0016 decision 6's
/// totality property true as stated rather than true by luck. Neither case is
/// reachable in practice: it would take one interface accumulating nineteen
/// thousand interactions and tombstones (note §4.2).
fn check_field_number(owner: &str, name: &str, number: u32) -> Result<(), GenerateError> {
    if PROTO_RESERVED.contains(&number) {
        return Err(GenerateError {
            message: format!(
                "{owner}.{name} takes field number {number}, which is reserved by protobuf \
                 itself (19000 to 19999). Renumber the declaration."
            ),
        });
    }
    if number > PROTO_MAX_FIELD_NUMBER {
        return Err(GenerateError {
            message: format!(
                "{owner}.{name} takes field number {number}, above proto's largest field \
                 number {PROTO_MAX_FIELD_NUMBER}."
            ),
        });
    }
    Ok(())
}

/// Tier 1 (ADR-0013 decision 2): the typl surface. A struct becomes a
/// `message`; a named scalar inlines to its backing scalar at each use site
/// (design §3.1). An enum becomes a proto3 `enum` ([`emit_enum`]). A union
/// becomes a `message` wrapping a `oneof` ([`emit_union`]). A constant is not
/// emitted (ADR-0013 decision 5). An enum set, like a named scalar, resolves
/// at each use site ([`named_field_type`]). A named scalar, an enum and an
/// enum set each also get a root message `<Name>Box`, emitted after the
/// declared messages and enums ([`emit_root_boxes`]). An array
/// becomes `repeated`, and a map becomes `map<K, V>` (both [`field_type_text`]
/// through [`resolve_field_type`]). A tuple has no proto3 equivalent, so it
/// induces a message of its own, collected into `tuples` during the walk and
/// emitted by [`emit_induced_tuples`] after the root boxes.
fn emit_messages(
    out: &mut String,
    packages: Packages,
    names: &Names,
    imports: &mut BTreeSet<String>,
    original_count: usize,
) -> Result<(), GenerateError> {
    let mut tuples: Vec<InducedTuple> = Vec::new();
    for (index, decl) in packages.package.decls.iter().enumerate() {
        match &decl.kind {
            Some(v2::decl::Kind::StructDef(def)) => {
                if index < original_count {
                    names.at(Site::Declaration(index))?;
                    emit_struct(
                        out,
                        packages,
                        (index, &decl.name),
                        def,
                        &mut tuples,
                        names,
                        imports,
                    )?;
                } else {
                    names.at(Site::Declaration(index))?;
                    let tuple = v2::TupleType {
                        fields: def
                            .members
                            .iter()
                            .filter_map(|member| {
                                let v2::struct_member::Member::Field(field) =
                                    member.member.as_ref()?
                                else {
                                    return None;
                                };
                                Some(v2::TupleField {
                                    name: field.name.clone(),
                                    r#type: field.r#type.clone(),
                                })
                            })
                            .collect(),
                    };
                    emit_induced_tuple(
                        out,
                        packages,
                        &InducedTuple {
                            name: decl.name.clone(),
                            source: decl.name.clone(),
                            tuple,
                        },
                        &mut tuples,
                        imports,
                    )?;
                }
            }
            Some(v2::decl::Kind::EnumDef(def)) => emit_enum(out, index, &decl.name, def, names)?,
            Some(v2::decl::Kind::UnionDef(def)) => {
                emit_union(out, packages, index, &decl.name, def, names, imports)?;
            }
            _ => {}
        }
    }
    emit_root_boxes(out, packages, names, imports)?;
    emit_induced_tuples(out, packages, &mut tuples, names, imports)?;
    Ok(())
}

/// One root message per named scalar, enum and enum set the package
/// declares, in declaration order, so a payload of one of them has a message
/// a codec can encode — the rule ADR-0019 decision 8 gives the FlatBuffers
/// projection as a box table:
///
/// ```proto
/// message <Name>Box {
///   <the constraint comment a field of type <Name> carries, if any>
///   <type> value = 1;
/// }
/// ```
///
/// `<type>` and the comment are exactly what a struct field of type `<Name>`
/// gets in this package, because both come from [`named_field_type`] with the
/// declaration's own bare name: a named scalar gives its scalar and its
/// constraint comment, an enum its own name, and an enum set its width's
/// scalar and its bit lines. The field is never `optional`. Every declaration
/// of the three kinds gets a box, whether or not an interaction carries it. A
/// box is never the type of a field, so ADR-0017 decision 2, which rejects a
/// wrapper message at a field position, does not apply to it.
///
/// The box name takes part in the package's name collisions ([`Names`]): a
/// declared type named `<Name>Box`, or an induced tuple message of that name,
/// is refused rather than emitted twice.
fn emit_root_boxes(
    out: &mut String,
    packages: Packages,
    names: &Names,
    imports: &mut BTreeSet<String>,
) -> Result<(), GenerateError> {
    for (index, decl) in packages.package.decls.iter().enumerate() {
        if !matches!(
            decl.kind,
            Some(
                v2::decl::Kind::TypeDef(_)
                    | v2::decl::Kind::EnumDef(_)
                    | v2::decl::Kind::EnumSetDef(_)
            )
        ) {
            continue;
        }
        let name = &decl.name;
        let box_name = proto3_names::root_box_name(name);
        names.at(Site::RootBox(index))?;
        let (scalar, comment) = named_field_type(packages, &box_name, "value", name, imports)?;
        out.push_str(&format!("\nmessage {box_name} {{\n"));
        if let Some(comment) = comment {
            out.push_str(&format!("  {comment}\n"));
        }
        out.push_str(&format!("  {scalar} value = 1;\n}}\n"));
    }
    Ok(())
}

/// The comment line above an emitted enum that states which rule the RIDL
/// codecs apply to a value outside its list. The schema type itself is the
/// same for both: this target keeps any integer on the wire.
fn strictness_comment(open: bool) -> &'static str {
    if open {
        "// open: a value outside this list is valid and is kept"
    } else {
        "// strict: a value outside this list is not valid"
    }
}

/// One enum as one proto3 `enum` (design §3.1, §3.4): values keep their
/// explicitly assigned numbers, and a `Reserved` retires its number rather
/// than let it be reused (typl §7.4). Two proto3 rules force choices no typl
/// surface states. proto3 scopes an enum's values as siblings of the enum
/// itself, so two typl enums in one package that each declare a value named
/// `OK` would emit a redefinition `protoc` rejects — every emitted value is
/// therefore prefixed with the SCREAMING_SNAKE of its own enum's name
/// ([`proto3_names::prefixed_name`]).
/// proto3 also requires the first value in the emitted enum to be zero.
/// typl §8 assigns every value explicitly and does not require the
/// zero-valued member to be declared first, so a declared zero is moved to
/// lead regardless of its source position (`protoc` rejects a zero declared
/// out of order the same as a missing one). When no declared value is zero —
/// including when the zero slot is retired with `reserved 0` rather than
/// given a live member — `<PREFIX>_UNSPECIFIED = 0` is synthesized to fill
/// it; a retired zero slot is then a live value, not a reservation, so the
/// matching `reserved 0;` is dropped instead of also being emitted, which
/// `protoc` would reject as the same number claimed twice. A value outside
/// `i32` is refused: proto3 enum and reserved values are int32, and typl
/// admits int64 for reserved values; TYPL-225 rejects declared live values
/// outside int32 (typl §8).
///
/// Every value name this enum emits — the synthesized zero included — takes
/// part in the package's name collisions, because of the sibling scoping above: a
/// declared value spelling `<PREFIX>_UNSPECIFIED` after the transform, two
/// values of one enum colliding after it, or two enums whose names share one
/// SCREAMING_SNAKE prefix each synthesize the same `UNSPECIFIED` member, and
/// each would emit a redefinition `protoc` rejects, so each is refused
/// instead ([`Names`]). Two values of the enum that `protoc` compares as one
/// name, ignoring case, underscores and the enum's name at the front, are
/// refused too.
///
/// A tombstone that retires a *name* rather than a value (`reserved retired`,
/// typl §7.4) carries no number, and none is invented for it — a fabricated
/// `reserved 0;` would claim a live declared zero a second time. The retired
/// name still projects, as the value name it would have taken, so proto3's
/// own name reservation carries it: `reserved "<PREFIX>_<NAME>";`.
fn emit_enum(
    out: &mut String,
    index: usize,
    name: &str,
    def: &v2::EnumDef,
    names: &Names,
) -> Result<(), GenerateError> {
    names.at(Site::Declaration(index))?;
    out.push_str(&format!(
        "\n{}\nenum {name} {{\n",
        strictness_comment(def.open)
    ));

    let zero_declared = def.values.iter().any(|value| value.value == 0);
    if !zero_declared {
        let unspecified = proto3_names::prefixed_name(name, "UNSPECIFIED");
        names.at(Site::Synthesized(index))?;
        out.push_str(&format!("  {unspecified} = 0;\n"));
    }

    // A declared zero leads, whatever position it held in typl source order.
    let (zero_values, other_values): (Vec<_>, Vec<_>) = def
        .values
        .iter()
        .enumerate()
        .partition(|(_, value)| value.value == 0);
    for (position, value) in zero_values.into_iter().chain(other_values) {
        let number = i32::try_from(value.value).map_err(|_| GenerateError {
            message: format!(
                "{name}.{} takes value {}, outside proto3's int32 range for an enum value.",
                value.name, value.value
            ),
        })?;
        let member = proto3_names::prefixed_name(name, &value.name);
        names.at(Site::Member(index, position))?;
        out.push_str(&format!("  {member} = {number};\n"));
    }

    for (slot, reserved) in def.reserved.iter().enumerate() {
        match reserved.value {
            Some(retired) => {
                // The synthesized `UNSPECIFIED = 0` above already fills a
                // retired zero slot as a live value; reserving it too is the
                // same number claimed twice, which `protoc` rejects.
                if retired == 0 && !zero_declared {
                    continue;
                }
                let retired = i32::try_from(retired).map_err(|_| GenerateError {
                    message: format!(
                        "{name} retires value {retired}, outside proto3's int32 range for an \
                         enum value."
                    ),
                })?;
                out.push_str(&format!("  reserved {retired};\n"));
            }
            None => {
                let Some(retired_name) = reserved.name.as_deref() else {
                    return Err(GenerateError {
                        message: format!(
                            "{name} carries a `reserved` entry with neither a value nor a \
                             name in the IR."
                        ),
                    });
                };
                let projected = proto3_names::prefixed_name(name, retired_name);
                names.at(Site::Reserved(index, slot))?;
                out.push_str(&format!("  reserved \"{projected}\";\n"));
            }
        }
    }
    out.push_str("}\n");
    Ok(())
}

/// Where an optional array or map was found: a field of a struct, or a field
/// of a tuple. The two take different advice.
#[derive(Clone, Copy)]
enum FieldSite {
    Struct,
    Tuple,
}

/// Refuses an optional array or map at the field `path` names in the source
/// (`Owner.field`, or `Owner.field.tupleField` for a tuple field): proto3
/// cannot mark a repeated or map field absent, and no value is spare to carry
/// the fact in-band, so ADR-0013 decision 7's last clause applies. Any other
/// type passes, whether optional or not. The rule is
/// [`proto3::optional_repeated`], which the proto3 sizer in `ridl-ir` also
/// reads, so a payload this refuses has no proto3 bound.
fn refuse_optional_repeated(
    path: &str,
    site: FieldSite,
    ty: &v2::FieldType,
) -> Result<(), GenerateError> {
    let Some(repeated) = proto3::optional_repeated(ty) else {
        return Ok(());
    };
    let (kind, proto_field) = match repeated {
        proto3::Repeated::Array => ("array", "repeated"),
        proto3::Repeated::Map => ("map", "map"),
    };
    let advice = match site {
        FieldSite::Struct => {
            format!(
                "Remove the `?`, or wrap the {kind} in a struct, whose absence proto3 can track."
            )
        }
        FieldSite::Tuple => format!(
            "Remove the `?` from the tuple field, or declare a struct that holds the {kind} \
             and give the tuple field that struct's type, whose absence proto3 can track."
        ),
    };
    Err(GenerateError {
        message: format!(
            "{path} is an optional {kind}, and proto3 cannot mark a {proto_field} field \
             absent: an absent {kind} is indistinguishable from an empty one, and no value \
             is spare to carry the fact in-band, so this backend refuses rather than \
             choosing silently (ADR-0013 decision 7). {advice}"
        ),
    })
}

/// One struct as one `message`: field numbers are the typl §7.4 ordinals, a
/// tombstone emits proto `reserved`, and a `?` field takes the proto3
/// `optional` keyword, because proto3 represents absence structurally
/// (ADR-0013 decision 7) — except on an array or map field, where it has no
/// structural absence to offer (`optional repeated` does not parse, and a map
/// field takes no label) and the type leaves no in-band value spare, so
/// decision 7's last clause applies: the backend refuses with a diagnostic
/// rather than choosing silently.
///
/// Field names go through the pinned transform — proto3's field namespace is
/// snake_case. RIDL-149 refuses a compiled package where two field names
/// collide under it (ADR-0016 decision 4), and the name check ([`Names`])
/// refuses the same collision for IR handed to this backend directly, so
/// totality does not depend on the caller having run the semantic pass. The
/// name check also refuses two fields whose default JSON names or C++ accessors
/// collide, and a type reference that `protoc` would resolve to the entry
/// message of a map field of the struct.
fn emit_struct(
    out: &mut String,
    packages: Packages,
    (index, name): (usize, &str),
    def: &v2::StructDef,
    tuples: &mut Vec<InducedTuple>,
    names: &Names,
    imports: &mut BTreeSet<String>,
) -> Result<(), GenerateError> {
    out.push_str(&format!("\nmessage {name} {{\n"));
    for (position, member) in def.members.iter().enumerate() {
        match &member.member {
            Some(v2::struct_member::Member::Reserved(reserved)) => {
                out.push_str(&format!("  reserved {};\n", reserved.ordinal));
            }
            Some(v2::struct_member::Member::Field(field)) => {
                check_field_number(name, &field.name, field.ordinal)?;
                let field_name = ridl_ir::name::snake_case(&field.name);
                names.at(Site::Member(index, position))?;
                let optional = matches!(&field.r#type, Some(ty) if ty.optional);
                if let Some(ty) = &field.r#type {
                    refuse_optional_repeated(
                        &format!("{name}.{}", field.name),
                        FieldSite::Struct,
                        ty,
                    )?;
                }
                let (scalar, comment) = field_type_text(packages, name, field, tuples, imports)?;
                if let Some(comment) = comment {
                    out.push_str(&format!("  {comment}\n"));
                }
                let optional = if optional { "optional " } else { "" };
                out.push_str(&format!(
                    "  {optional}{scalar} {field_name} = {};\n",
                    field.ordinal
                ));
            }
            None => {}
        }
    }
    // The accessor refusals follow every field, the getters first.
    for position in 0..def.members.len() {
        names.at(Site::Getter(index, position))?;
    }
    for position in 0..def.members.len() {
        names.at(Site::Accessor(index, position))?;
    }
    out.push_str("}\n");
    Ok(())
}

/// One union as one `message` wrapping a `oneof` (design §3.1). An arm's
/// field number is its typl §7.4 ordinal — an identity mapping — and an
/// arm's name goes through the pinned transform, the same as a struct field
/// (ADR-0016 decisions 1 and 2). A retired arm's `reserved N;` is emitted at
/// the message level, outside the `oneof` body, because proto3 does not
/// admit a `reserved` statement inside one. An arm carries no constraint
/// comment: unlike a struct field, a `oneof` arm has no line of its own
/// before it to hold one.
///
/// A union whose every arm is retired emits the message with its `reserved`
/// statements and no `oneof` block at all: proto3 requires a oneof to hold at
/// least one field, and retiring the last live arm is an ordinary evolution
/// state, not an error. The oneof's own name shares the enclosing message's
/// symbol table with the arm names, so `value` is claimed first, and an arm
/// projecting to `value` — or two arms projecting to one name — is refused
/// rather than emitted as a redefinition ([`Names`]).
fn emit_union(
    out: &mut String,
    packages: Packages,
    index: usize,
    name: &str,
    def: &v2::UnionDef,
    names: &Names,
    imports: &mut BTreeSet<String>,
) -> Result<(), GenerateError> {
    names.at(Site::Declaration(index))?;
    out.push_str(&format!("\nmessage {name} {{\n"));
    if !def.arms.is_empty() {
        out.push_str("  oneof value {\n");
        for (position, arm) in def.arms.iter().enumerate() {
            check_field_number(name, &arm.name, arm.ordinal)?;
            let arm_name = ridl_ir::name::snake_case(&arm.name);
            names.at(Site::Member(index, position))?;
            let (scalar, _comment) =
                named_field_type(packages, name, &arm.name, &arm.type_ref, imports)?;
            out.push_str(&format!("    {scalar} {arm_name} = {};\n", arm.ordinal));
        }
        out.push_str("  }\n");
    }
    for reserved in &def.reserved {
        out.push_str(&format!("  reserved {};\n", reserved.ordinal));
    }
    out.push_str("}\n");
    Ok(())
}

/// The proto3 type of one field, with the comment a named scalar leaves at
/// its use site (design §3.2). `tuples` collects a tuple type reached along
/// the way, for [`emit_induced_tuples`] to emit as a message after the
/// declaration that reached it (proto3 has no tuple, design §3.1).
fn field_type_text(
    packages: Packages,
    owner: &str,
    field: &v2::Field,
    tuples: &mut Vec<InducedTuple>,
    imports: &mut BTreeSet<String>,
) -> Result<(String, Option<String>), GenerateError> {
    let Some(ty) = field.r#type.as_ref() else {
        return Err(GenerateError {
            message: format!("{owner}.{} carries no type in the IR.", field.name),
        });
    };
    let hint = proto3_names::field_tuple_name(owner, &field.name);
    resolve_field_type(packages, owner, &field.name, &hint, ty, tuples, imports)
}

/// The proto3 type at one field position, recursing into an array element, a
/// map key and value, and — through [`field_type_text`] and
/// [`emit_induced_tuple`] — a tuple field, every position typl gives a
/// [`v2::FieldType`] of its own (typl §7, §11, §12).
///
/// `hint` is the CamelCase name a tuple reached at this exact position would
/// take as a generated message (design §3.1): `<OwnerType><FieldName>` at
/// the field itself, extended with `Element` for an array element and
/// `Value` for a map value — proto3 forbids a map key from being a message,
/// so a tuple never reaches the key position (TYPL-209 already requires an
/// integral or string key, and [`map_key_text`] refuses the rest).
fn resolve_field_type(
    packages: Packages,
    owner: &str,
    field_name: &str,
    hint: &str,
    ty: &v2::FieldType,
    tuples: &mut Vec<InducedTuple>,
    imports: &mut BTreeSet<String>,
) -> Result<(String, Option<String>), GenerateError> {
    match ty.kind.as_ref() {
        Some(v2::field_type::Kind::Primitive(primitive)) => {
            Ok((proto_primitive(*primitive).to_string(), None))
        }
        Some(v2::field_type::Kind::InlineScalar(td)) => Ok((proto_scalar(td).to_string(), None)),
        Some(v2::field_type::Kind::Named(reference)) => {
            named_field_type(packages, owner, field_name, reference, imports)
        }
        Some(v2::field_type::Kind::Array(array)) => {
            let element = array.element.as_ref().ok_or_else(|| GenerateError {
                message: format!(
                    "{owner}.{field_name} declares an array with no element type in the IR."
                ),
            })?;
            // proto3 has no nested `repeated` and no `repeated` map field —
            // checked here, before resolving the element, so neither
            // rejection reaches `protoc` as a schema it must itself refuse.
            match element.kind.as_ref() {
                Some(v2::field_type::Kind::Array(_)) => {
                    return Err(GenerateError {
                        message: format!(
                            "{owner}.{field_name} is an array of arrays, which proto3 does \
                             not admit as an array element type."
                        ),
                    });
                }
                Some(v2::field_type::Kind::Map(_)) => {
                    return Err(GenerateError {
                        message: format!(
                            "{owner}.{field_name} is an array of maps, which proto3 does \
                             not admit as an array element type."
                        ),
                    });
                }
                _ => {}
            }
            let (element_text, comment) = resolve_field_type(
                packages,
                owner,
                field_name,
                &proto3_names::element_tuple_name(hint),
                element,
                tuples,
                imports,
            )?;
            Ok((format!("repeated {element_text}"), comment))
        }
        Some(v2::field_type::Kind::Map(map)) => {
            let key = map.key.as_ref().ok_or_else(|| GenerateError {
                message: format!("{owner}.{field_name} declares a map with no key type in the IR."),
            })?;
            let value = map.value.as_ref().ok_or_else(|| GenerateError {
                message: format!(
                    "{owner}.{field_name} declares a map with no value type in the IR."
                ),
            })?;
            // proto3 forbids a map value from being `repeated` or another
            // map — checked here, before resolving the value, so neither
            // rejection reaches `protoc` as a schema it must itself refuse.
            match value.kind.as_ref() {
                Some(v2::field_type::Kind::Array(_)) => {
                    return Err(GenerateError {
                        message: format!(
                            "{owner}.{field_name} maps to a repeated value, which proto3 \
                             does not admit as a map value type."
                        ),
                    });
                }
                Some(v2::field_type::Kind::Map(_)) => {
                    return Err(GenerateError {
                        message: format!(
                            "{owner}.{field_name} maps to another map, which proto3 does \
                             not admit as a map value type."
                        ),
                    });
                }
                _ => {}
            }
            let key_text = map_key_text(packages, owner, field_name, key, imports)?;
            let (value_text, comment) = resolve_field_type(
                packages,
                owner,
                field_name,
                &proto3_names::value_tuple_name(hint),
                value,
                tuples,
                imports,
            )?;
            Ok((format!("map<{key_text}, {value_text}>"), comment))
        }
        Some(v2::field_type::Kind::Tuple(tuple)) => {
            tuples.push(InducedTuple {
                name: hint.to_string(),
                source: format!("{owner}.{field_name}"),
                tuple: tuple.clone(),
            });
            Ok((hint.to_string(), None))
        }
        Some(_) => Err(GenerateError {
            message: format!(
                "{owner}.{field_name} has a stream type, which this backend does not \
                 project — tier 1 covers the typl surface only (ADR-0013 decision 2)."
            ),
        }),
        None => Err(GenerateError {
            message: format!("{owner}.{field_name} carries no type in the IR."),
        }),
    }
}

fn map_key_text(
    packages: Packages,
    owner: &str,
    field_name: &str,
    key: &v2::FieldType,
    imports: &mut BTreeSet<String>,
) -> Result<String, GenerateError> {
    // `Ok` is the scalar the key projects to. `Err` is the name of a message
    // or enum a named key resolved to, which proto3 never admits as a key;
    // the refusal below names it.
    let projected: Result<proto3::Scalar, String> = match key.kind.as_ref() {
        Some(v2::field_type::Kind::Primitive(primitive)) => Ok(proto3::primitive(*primitive)),
        // A key written with a length bound, and a bare `string`/`bytes` key,
        // which carries typl's `[0..256]` default (typl §4.4–§4.5). The bound
        // is constraint information, which proto3 cannot carry, so it
        // projects to the backing scalar like any other inline scalar.
        Some(v2::field_type::Kind::InlineScalar(td)) => Ok(proto3::scalar(td)),
        Some(v2::field_type::Kind::Named(reference)) => {
            let (decl, _) = resolve_named(packages, owner, field_name, reference)?;
            match &decl.kind {
                Some(v2::decl::Kind::TypeDef(td)) => Ok(proto3::scalar(td)),
                Some(v2::decl::Kind::EnumSetDef(esd)) => Ok(proto3::enum_set_scalar(esd.width)),
                // A struct, enum or union is a message or enum name, with the
                // import a foreign one takes; any other kind is refused by
                // `named_field_type` as it is at a field position.
                _ => Err(named_field_type(packages, owner, field_name, reference, imports)?.0),
            }
        }
        _ => {
            return Err(GenerateError {
                message: format!(
                    "{owner}.{field_name} uses a map key type proto3 cannot carry — a map \
                     key must be an integral or string type."
                ),
            });
        }
    };
    // The admitted set is `Scalar::admitted_as_map_key` in `ridl-ir`, shared
    // with `ridl_ir::projection::size`, whose proto3 sizer refuses the same
    // keys.
    let text = match projected {
        Ok(scalar) if scalar.admitted_as_map_key() => return Ok(scalar.as_str().to_string()),
        Ok(scalar) => scalar.as_str().to_string(),
        Err(name) => name,
    };
    Err(GenerateError {
        message: format!(
            "{owner}.{field_name} uses `{text}` as a map key, which proto3 does not \
             admit — a map key must be an integral or string type."
        ),
    })
}

/// A tuple type reached while walking the package, to be emitted as a
/// message after the declaration that reached it — proto3 has no tuple
/// (design §3.1). Matches the pattern `ridl-backend-rust`'s `InducedTuple`
/// uses: a tuple is anonymous in source, so it is collected into a flat
/// worklist during the walk and drained afterwards ([`emit_induced_tuples`]),
/// which is also where a tuple nested inside another tuple, an array element
/// or a map value is found.
#[derive(Debug, Clone)]
struct InducedTuple {
    /// The generated message name: `<OwnerType><FieldName>` in CamelCase, or
    /// that name extended for a position reached through the field
    /// ([`resolve_field_type`]).
    name: String,
    /// The source path of the field that reached the tuple, `Owner.field`,
    /// extended with a tuple field's name for a tuple nested in a tuple, so
    /// that a refusal inside the tuple names what the source declares rather
    /// than the generated message.
    source: String,
    tuple: v2::TupleType,
}

/// Emits every tuple type the walk in [`emit_messages`] reached, as a
/// message named for the path that reached it. The worklist is drained
/// rather than iterated once: emitting one induced message's fields can
/// discover a tuple nested inside it, which is appended to `tuples` and
/// picked up by a later pass of this same loop.
///
/// Two different tuples reaching the same generated name is refused rather
/// than resolved by picking one: nothing upstream keeps two field paths from
/// mangling to the same CamelCase string, and there is no sound way to
/// choose between two different message shapes for one name. The generated
/// name also takes part in the package's name collisions, because nothing keeps a field
/// path from mangling to a name the package already declares — `PointPair`
/// induced at `Point.pair` beside a declared `struct PointPair` — and that
/// too is a redefinition `protoc` rejects ([`Names`]).
fn emit_induced_tuples(
    out: &mut String,
    packages: Packages,
    tuples: &mut Vec<InducedTuple>,
    names: &Names,
    imports: &mut BTreeSet<String>,
) -> Result<(), GenerateError> {
    let mut seen: HashSet<String> = HashSet::new();
    let mut index = 0;
    while index < tuples.len() {
        let induced = tuples[index].clone();
        names.at(Site::Tuple(index))?;
        index += 1;
        if !seen.insert(induced.name.clone()) {
            continue;
        }
        emit_induced_tuple(out, packages, &induced, tuples, imports)?;
    }
    Ok(())
}

/// One induced tuple message: positional fields `field_1`, `field_2`, …
/// numbered from 1 (design §3.1). A tuple field is always named in typl
/// source (typl §11), but positional access is what a tuple actually offers,
/// so the generated message uses the position rather than carry the source
/// name onto the wire. A `?` field takes the proto3 `optional` keyword, as a
/// struct field does, so that `Some(0)` and `None` stay distinct on the wire;
/// an optional array or map is refused (see [`emit_struct`]).
fn emit_induced_tuple(
    out: &mut String,
    packages: Packages,
    induced: &InducedTuple,
    tuples: &mut Vec<InducedTuple>,
    imports: &mut BTreeSet<String>,
) -> Result<(), GenerateError> {
    out.push_str(&format!("\nmessage {} {{\n", induced.name));
    for (index, field) in induced.tuple.fields.iter().enumerate() {
        let ordinal = u32::try_from(index + 1).map_err(|_| GenerateError {
            message: format!(
                "{} has more tuple fields than fit a proto field number.",
                induced.name
            ),
        })?;
        let field_name = format!("field_{ordinal}");
        check_field_number(&induced.name, &field_name, ordinal)?;
        let ty = field.r#type.as_ref().ok_or_else(|| GenerateError {
            message: format!("{}.{field_name} carries no type in the IR.", induced.name),
        })?;
        refuse_optional_repeated(
            &format!("{}.{}", induced.source, field.name),
            FieldSite::Tuple,
            ty,
        )?;
        let hint = proto3_names::nested_tuple_name(&induced.name, index);
        // A refusal inside the field names the source path, so the owner is
        // the tuple's source path and the field its source name.
        let (scalar, comment) = resolve_field_type(
            packages,
            &induced.source,
            &field.name,
            &hint,
            ty,
            tuples,
            imports,
        )?;
        if let Some(comment) = comment {
            out.push_str(&format!("  {comment}\n"));
        }
        let optional = if ty.optional { "optional " } else { "" };
        out.push_str(&format!("  {optional}{scalar} {field_name} = {ordinal};\n"));
    }
    out.push_str("}\n");
    Ok(())
}

/// The declaration `reference` names from a field of `owner`, and the package
/// it is qualified with when it is a foreign one (`pkg.Name`); refused when
/// no such declaration is in the packages given to this backend.
fn resolve_named<'a, 'r>(
    packages: Packages<'a>,
    owner: &str,
    field_name: &str,
    reference: &'r str,
) -> Result<(&'a v2::Decl, Option<&'r str>), GenerateError> {
    match reference.rsplit_once('.') {
        Some((referenced_package, member)) => {
            let resolved = packages
                .others
                .iter()
                .find(|candidate| candidate.name == referenced_package)
                .and_then(|candidate| candidate.decls.iter().find(|decl| decl.name == member));
            let Some(decl) = resolved else {
                return Err(GenerateError {
                    message: format!(
                        "{owner}.{field_name} references `{reference}`, which cannot be \
                         resolved — no package `{referenced_package}` with a declaration \
                         named `{member}` was given to this backend."
                    ),
                });
            };
            Ok((decl, Some(referenced_package)))
        }
        None => {
            let Some(decl) = packages
                .package
                .decls
                .iter()
                .find(|decl| decl.name == *reference)
            else {
                return Err(GenerateError {
                    message: format!(
                        "{owner}.{field_name} references `{reference}`, which is not a \
                         declaration of this package."
                    ),
                });
            };
            Ok((decl, None))
        }
    }
}

/// A resolved named-type reference at a field position. A named scalar
/// inlines to its backing scalar and leaves its name, unit, range and step
/// as a comment; an enum set inlines to an integer with its bits as a
/// comment ([`enum_set_field_type`]) — **whether the reference is local or
/// foreign**, because a field never names a declaration of either, so no
/// field needs another file's import for one (design §3.1, §3.2); the root
/// box message each gets ([`emit_root_boxes`]) is never a field's type.
/// `ridl.std` is not a special case of this: every one of its members is a
/// named scalar (typl reference Appendix A), so it always takes this same
/// inlining path. A struct reference names the message it becomes; an enum
/// reference names the `enum` it becomes ([`emit_enum`]); a union reference
/// names the `message` it becomes ([`emit_union`]) — a union is legal
/// wherever data is legal (typl §10), the same as a struct or an enum — and
/// each of those three is qualified `pkg.Name` when foreign, with `imports`
/// gaining `pkg.proto` ([`qualified_message_name`]): they are the only typl
/// kinds a field names as a declaration, so they are the only case an import
/// is needed.
///
/// A reference is cross-package exactly when it carries a `.` — the IR's
/// canonical form gives a cross-package reference as the fully qualified
/// `pkg.Name` and a same-package one as the bare `Name`, never an import
/// alias (`ridl_ir::v2::referenced_packages`'s doc comment). A same-package
/// reference is looked up in `package.decls`; a cross-package one is looked
/// up in `others`, the other packages this backend was given — this
/// resolution has to happen before the inline-or-qualify decision above
/// either way, because that decision depends on the referenced
/// declaration's own kind. A foreign reference `others` cannot resolve — no
/// package by that name is present, or it holds no declaration by that name
/// — is refused rather than emitted as a name `protoc` would then fail to
/// resolve.
fn named_field_type(
    packages: Packages,
    owner: &str,
    field_name: &str,
    reference: &str,
    imports: &mut BTreeSet<String>,
) -> Result<(String, Option<String>), GenerateError> {
    let (decl, foreign_package) = resolve_named(packages, owner, field_name, reference)?;
    match &decl.kind {
        Some(v2::decl::Kind::TypeDef(td)) => Ok((
            proto_scalar(td).to_string(),
            Some(constraint_comment(reference, td)),
        )),
        Some(v2::decl::Kind::StructDef(_)) => {
            Ok(qualified_message_name(decl, foreign_package, imports))
        }
        Some(v2::decl::Kind::EnumDef(_)) => {
            Ok(qualified_message_name(decl, foreign_package, imports))
        }
        Some(v2::decl::Kind::EnumSetDef(esd)) => Ok(enum_set_field_type(esd)),
        Some(v2::decl::Kind::UnionDef(_)) => {
            Ok(qualified_message_name(decl, foreign_package, imports))
        }
        _ => Err(GenerateError {
            message: format!(
                "{owner}.{field_name} references `{reference}`, a declaration kind that \
                 cannot be a field's type — only a named scalar, struct, enum, enum set or \
                 union may be referenced from a field position."
            ),
        }),
    }
}

/// The proto3 name of a resolved struct, enum or union reference: the bare
/// declaration name for a same-package reference, or `pkg.Name` for a
/// foreign one, with `imports` gaining that package's `import "pkg.proto";`
/// line. Neither carries a constraint comment — that exists only for a
/// named scalar, which never reaches this function ([`named_field_type`]).
fn qualified_message_name(
    decl: &v2::Decl,
    foreign_package: Option<&str>,
    imports: &mut BTreeSet<String>,
) -> (String, Option<String>) {
    match foreign_package {
        Some(referenced_package) => {
            imports.insert(format!("{referenced_package}.proto"));
            (format!("{referenced_package}.{}", decl.name), None)
        }
        None => (decl.name.clone(), None),
    }
}

/// The proto3 scalar and use-site comment for an enum set (design §3.3). A
/// proto enum field holds one value, and an enum set is a combination of
/// bits, so it is not a proto3 `enum` — like a named scalar, it resolves at
/// each use site instead (its root box message, [`emit_root_boxes`], holds
/// this same type). The scalar is the one `proto_scalar`
/// gives its declared width; the bit names and positions become one comment
/// line each, in the form `LOW_FUEL = bit 0`.
fn enum_set_field_type(esd: &v2::EnumSetDef) -> (String, Option<String>) {
    let scalar = proto3::enum_set_scalar(esd.width).as_str();
    let lines: Vec<String> = esd
        .bits
        .iter()
        .map(|bit| format!("// {} = bit {}", bit.name, bit.value))
        .collect();
    let comment = if lines.is_empty() {
        None
    } else {
        Some(lines.join("\n  "))
    };
    (scalar.to_string(), comment)
}

/// The proto3 scalar for a resolved typl width (typl Appendix D). The table
/// is `ridl_ir::projection::proto3::scalar`, which holds it once for this
/// emitter and for the proto3 size bound `ridl_ir::projection::size` derives,
/// so the two cannot disagree; the rationale for each row is documented there.
fn proto_scalar(td: &v2::TypeDef) -> &'static str {
    proto3::scalar(td).as_str()
}

/// The proto3 scalar for a bare primitive at a field position
/// (`ridl_ir::projection::proto3::primitive`).
fn proto_primitive(primitive: i32) -> &'static str {
    proto3::primitive(primitive).as_str()
}

/// The constraint information proto3 has no construct for, as a comment
/// (design §3.2). This is the only home for it: the alternative — a
/// published options extension over `google.protobuf.FieldOptions` — was
/// rejected for v0.1 because it serves a consumer that does not exist, and
/// the IR is already the machine-readable contract.
fn constraint_comment(declared: &str, td: &v2::TypeDef) -> String {
    let mut form = Vec::new();
    if let Some(v2::backing::Kind::Unit(unit)) = td.backing.as_ref().and_then(|b| b.kind.as_ref()) {
        form.push(unit.clone());
    }
    if let Some(constraint) = &td.constraint {
        let rendered = render_constraint(constraint);
        if !rendered.is_empty() {
            form.push(rendered);
        }
    }
    if form.is_empty() {
        format!("// {declared}")
    } else {
        format!("// {declared} — {}", form.join(" "))
    }
}

/// The source form of a scalar constraint (typl §5.2–§5.5): the range
/// bracket with its optional step, the length bracket, and the `matches`
/// pattern, which the output spells `match`, the earlier keyword. The strings are
/// canonical text already (ADR-0007 decision 9), so they are joined, never
/// reformatted.
fn render_constraint(constraint: &v2::Constraint) -> String {
    let mut parts = Vec::new();
    if constraint.min.is_some() || constraint.max.is_some() || constraint.step.is_some() {
        let min = constraint.min.as_deref().unwrap_or("");
        let max = constraint.max.as_deref().unwrap_or("");
        let step = match &constraint.step {
            Some(step) => format!(" step {step}"),
            None => String::new(),
        };
        parts.push(format!("[{min}..{max}{step}]"));
    }
    match (constraint.len_min, constraint.len_max) {
        // A fixed `[N]` constraint has len_min == len_max == N.
        (Some(min), Some(max)) if min == max => parts.push(format!("[{min}]")),
        (None, None) => {}
        (min, max) => parts.push(format!(
            "[{}..{}]",
            min.map(|bound| bound.to_string()).unwrap_or_default(),
            max.map(|bound| bound.to_string()).unwrap_or_default()
        )),
    }
    // A pattern given by a named regex constant renders by that name, the
    // way it was written (typl §5.3, §6.2).
    for clause in ridl_ir::pattern::ir_match_clauses(constraint).clauses {
        if let Some(name) = clause.pattern_const {
            parts.push(format!("match {name}"));
        } else if let Some(pattern) = clause.pattern {
            parts.push(format!("match {pattern}"));
        }
    }
    parts.join(" ")
}

/// Tier 2 (ADR-0013 decision 3): one enum per interface shape, interface-wide
/// and kind-blind, matching ridl §11's single ordinal sequence. Retired
/// ordinals are held against reuse with `reserved`, and an `UNSPECIFIED = 0`
/// member leads because ridl ordinals are 1-based.
///
/// The table's enum name and every member name take part in the package's
/// name collisions ([`Names`]): a declared type named `<Interface>Ordinal`, an
/// interaction named `unspecified`, or two interactions whose names collide
/// after the transform would each emit a redefinition `protoc` rejects, so
/// each is refused instead. So are two member names that `protoc` compares as
/// one, such as those of the interactions `x_1` and `x1`.
fn emit_identity_tables(
    out: &mut String,
    package: &v2::Package,
    names: &Names,
) -> Result<(), GenerateError> {
    for (index, shape) in package.shapes().enumerate() {
        let enum_name = proto3_names::table_name(shape.name);
        names.at(Site::Table(index))?;

        out.push_str(&format!("\nenum {enum_name} {{\n"));
        let unspecified = proto3_names::prefixed_name(&enum_name, "UNSPECIFIED");
        names.at(Site::TableZero(index))?;
        out.push_str(&format!("  {unspecified} = 0;\n"));

        for (slot, decl) in shape.interface.interactions.iter().enumerate() {
            match &decl.kind {
                Some(v2::decl::Kind::ReservedSlot(reserved)) => {
                    out.push_str(&format!("  reserved {};\n", reserved.ordinal));
                }
                // A nested member is no interaction: it has no wire identity.
                // The nested interface is written once, as its own interface,
                // and its instances share its ordinal space (ADR-0037).
                Some(v2::decl::Kind::NestedMember(_)) => {}
                _ => {
                    check_field_number(shape.name, &decl.name, decl.ordinal)?;
                    let member = proto3_names::prefixed_name(&enum_name, &decl.name);
                    names.at(Site::Slot(index, slot))?;
                    out.push_str(&format!("  {member} = {};\n", decl.ordinal));
                }
            }
        }
        out.push_str("}\n");
    }
    Ok(())
}
