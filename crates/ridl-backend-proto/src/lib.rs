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

use ridl_ir::codegen::{self, v1, wire};
use ridl_ir::projection::proto3::{self, PROTO_MAX_FIELD_NUMBER, PROTO_RESERVED};
use ridl_ir::v2;
use std::collections::{BTreeSet, HashMap, HashSet};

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
    // One package scope spans both walks, because the identity tables are
    // package-level enums the same as the declared ones: a declared type
    // named `<Interface>Ordinal` and the generated table for `<Interface>`
    // collide, and only a scope that has seen both can refuse it.
    let mut names = SymbolScope::package(&package.name);

    let mut body = String::new();
    emit_messages(
        &mut body,
        packages,
        &mut names,
        &mut imports,
        original_count,
    )?;
    emit_identity_tables(&mut body, &package, &mut names)?;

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

/// One proto3 symbol scope, tracking every name this backend emits into it so
/// a second claim on one name is refused before `protoc` sees the
/// redefinition. proto3 gives this backend two name scopes to respect: the
/// **package** — the top-level message and enum names, plus every enum's
/// value names, which proto3 scopes as siblings of their enum rather than
/// inside it — and one **message's body**, where the field names and the
/// `oneof` names share one table. (Field numbers, the third symbol space, are
/// [`check_field_number`]'s.) This is ADR-0016 decision 6's totality property
/// applied to names the way [`check_field_number`] applies it to numbers: the
/// projection is defined for every input, or the backend refuses with a
/// diagnostic rather than emitting a schema the target rejects. Derived C++
/// accessors of struct fields are checked separately by [`emit_struct`] against
/// getters and other derived accessors; they are not names declared in the schema.
struct SymbolScope {
    /// Named in the refusal: ``package `veh.common` `` or ``message `Payload` ``.
    scope: String,
    /// Each projected name, to the plain description of the construct that
    /// claimed it — quoted back when a second claim on the name is refused.
    claimed: HashMap<String, String>,
}

impl SymbolScope {
    fn package(name: &str) -> Self {
        Self {
            scope: format!("package `{name}`"),
            claimed: HashMap::new(),
        }
    }

    fn message(name: &str) -> Self {
        Self {
            scope: format!("message `{name}`"),
            claimed: HashMap::new(),
        }
    }

    /// Registers the proto3 name that `source` — a plain description such as
    /// ``struct `Reading` `` or ``value `PARK` of enum `GearPosition` `` — is
    /// about to emit. The second claim on one name is refused with an error
    /// naming both claimants.
    fn claim(&mut self, name: &str, source: &str) -> Result<(), GenerateError> {
        if let Some(previous) = self.claimed.insert(name.to_string(), source.to_string()) {
            return Err(GenerateError {
                message: format!(
                    "`{name}` is claimed twice in {}: once by {previous}, and again by \
                     {source}. proto3 rejects a name defined twice, so rename one of the \
                     two so their projected names differ.",
                    self.scope
                ),
            });
        }
        Ok(())
    }
}

/// A dotted address becomes one CamelCase proto identifier:
/// `corpus.baseline.Hvac` gives `CorpusBaselineHvac`. A named interface has no
/// dots, so its name passes through unchanged.
fn type_name(dotted: &str) -> String {
    dotted
        .split('.')
        .filter(|segment| !segment.is_empty())
        .map(|segment| {
            let mut chars = segment.chars();
            match chars.next() {
                Some(first) => first.to_uppercase().collect::<String>() + chars.as_str(),
                None => String::new(),
            }
        })
        .collect()
}

/// SCREAMING_SNAKE of a ridl name, built on the pinned transform so there is
/// exactly one case algorithm in the toolchain (ADR-0016 decision 2).
fn screaming_snake_case(name: &str) -> String {
    ridl_ir::name::snake_case(name).to_uppercase()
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
    names: &mut SymbolScope,
    imports: &mut BTreeSet<String>,
    original_count: usize,
) -> Result<(), GenerateError> {
    let mut tuples: Vec<InducedTuple> = Vec::new();
    for (index, decl) in packages.package.decls.iter().enumerate() {
        match &decl.kind {
            Some(v2::decl::Kind::StructDef(def)) => {
                if index < original_count {
                    emit_struct(out, packages, &decl.name, def, &mut tuples, names, imports)?;
                } else {
                    names.claim(&decl.name, "an interaction tuple named by lowering")?;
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
            Some(v2::decl::Kind::EnumDef(def)) => emit_enum(out, &decl.name, def, names)?,
            Some(v2::decl::Kind::UnionDef(def)) => {
                emit_union(out, packages, &decl.name, def, names, imports)?;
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
/// The box name is claimed in the package scope ([`SymbolScope`]): a declared
/// type named `<Name>Box`, or an induced tuple message of that name, is
/// refused rather than emitted twice.
fn emit_root_boxes(
    out: &mut String,
    packages: Packages,
    names: &mut SymbolScope,
    imports: &mut BTreeSet<String>,
) -> Result<(), GenerateError> {
    for decl in &packages.package.decls {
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
        let box_name = format!("{name}Box");
        names.claim(
            &box_name,
            &format!("the `{box_name}` message generated as the proto3 root of `{name}`"),
        )?;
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
/// therefore prefixed with `screaming_snake_case` of its own enum's name.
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
/// Every value name this enum emits — the synthesized zero included — is
/// claimed in the package scope, because of the sibling scoping above: a
/// declared value spelling `<PREFIX>_UNSPECIFIED` after the transform, two
/// values of one enum colliding after it, or two enums whose names share one
/// SCREAMING_SNAKE prefix each synthesize the same `UNSPECIFIED` member, and
/// each would emit a redefinition `protoc` rejects, so each is refused
/// instead ([`SymbolScope`]).
///
/// A tombstone that retires a *name* rather than a value (`reserved retired`,
/// typl §7.4) carries no number, and none is invented for it — a fabricated
/// `reserved 0;` would claim a live declared zero a second time. The retired
/// name still projects, as the value name it would have taken, so proto3's
/// own name reservation carries it: `reserved "<PREFIX>_<NAME>";`.
fn emit_enum(
    out: &mut String,
    name: &str,
    def: &v2::EnumDef,
    names: &mut SymbolScope,
) -> Result<(), GenerateError> {
    let prefix = screaming_snake_case(name);
    names.claim(name, &format!("enum `{name}`"))?;
    out.push_str(&format!(
        "\n{}\nenum {name} {{\n",
        strictness_comment(def.open)
    ));

    // The value names this enum itself emits, for the reserved-name check
    // below: a reserved name conflicts only with its own enum's live values,
    // unlike the package-wide claims above.
    let mut value_names: HashSet<String> = HashSet::new();

    let zero_declared = def.values.iter().any(|value| value.value == 0);
    if !zero_declared {
        let unspecified = format!("{prefix}_UNSPECIFIED");
        names.claim(
            &unspecified,
            &format!(
                "the `{unspecified} = 0` member synthesized for enum `{name}` (proto3 \
                 requires a zero-valued first member)"
            ),
        )?;
        value_names.insert(unspecified.clone());
        out.push_str(&format!("  {unspecified} = 0;\n"));
    }

    // A declared zero leads, whatever position it held in typl source order.
    let (zero_values, other_values): (Vec<_>, Vec<_>) =
        def.values.iter().partition(|value| value.value == 0);
    for value in zero_values.into_iter().chain(other_values) {
        let number = i32::try_from(value.value).map_err(|_| GenerateError {
            message: format!(
                "{name}.{} takes value {}, outside proto3's int32 range for an enum value.",
                value.name, value.value
            ),
        })?;
        let member = format!("{prefix}_{}", screaming_snake_case(&value.name));
        names.claim(&member, &format!("value `{}` of enum `{name}`", value.name))?;
        value_names.insert(member.clone());
        out.push_str(&format!("  {member} = {number};\n"));
    }

    for reserved in &def.reserved {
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
                let projected = format!("{prefix}_{}", screaming_snake_case(retired_name));
                if value_names.contains(&projected) {
                    return Err(GenerateError {
                        message: format!(
                            "`{projected}` is both a live value and a reserved name of enum \
                             `{name}`: a declared value and the tombstone `reserved \
                             {retired_name}` project to one proto3 name. Rename one of the \
                             two so their projected names differ."
                        ),
                    });
                }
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

// Follows protoc 29.3's kKeywordList and FieldName in
// src/google/protobuf/compiler/cpp/helpers.cc. The input is already snake_case.
fn cpp_field_name(name: &str) -> String {
    let keyword = matches!(
        name,
        // Kept for parity with protoc's list; cannot match a snake_case name.
        "NULL"
            | "alignas"
            | "alignof"
            | "and"
            | "and_eq"
            | "asm"
            | "assert"
            | "auto"
            | "bitand"
            | "bitor"
            | "bool"
            | "break"
            | "case"
            | "catch"
            | "char"
            | "class"
            | "compl"
            | "const"
            | "constexpr"
            | "const_cast"
            | "continue"
            | "decltype"
            | "default"
            | "delete"
            | "do"
            | "double"
            | "dynamic_cast"
            | "else"
            | "enum"
            | "explicit"
            | "export"
            | "extern"
            | "false"
            | "float"
            | "for"
            | "friend"
            | "goto"
            | "if"
            | "inline"
            | "int"
            | "long"
            | "mutable"
            | "namespace"
            | "new"
            | "noexcept"
            | "not"
            | "not_eq"
            | "nullptr"
            | "operator"
            | "or"
            | "or_eq"
            | "private"
            | "protected"
            | "public"
            | "register"
            | "reinterpret_cast"
            | "return"
            | "short"
            | "signed"
            | "sizeof"
            | "static"
            | "static_assert"
            | "static_cast"
            | "struct"
            | "switch"
            | "template"
            | "this"
            | "thread_local"
            | "throw"
            | "true"
            | "try"
            | "typedef"
            | "typeid"
            | "typename"
            | "union"
            | "unsigned"
            | "using"
            | "virtual"
            | "void"
            | "volatile"
            | "wchar_t"
            | "while"
            | "xor"
            | "xor_eq"
            | "char8_t"
            | "char16_t"
            | "char32_t"
            | "concept"
            | "consteval"
            | "constinit"
            | "co_await"
            | "co_return"
            | "co_yield"
            | "requires"
    );
    if keyword {
        format!("{name}_")
    } else {
        name.to_string()
    }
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
/// collide under it (ADR-0016 decision 4), and the message scope here refuses
/// the same collision for IR handed to this backend directly, so totality
/// does not depend on the caller having run the semantic pass.
///
/// C++ accessor spellings are compared after protoc's keyword escaping, which
/// can make two field getters collide. The accessor table also catches
/// collisions involving `has_<escaped>()` for a field marked `optional` or
/// `<escaped>_size()` for an array or map field, in either field order.
/// Union arms and the implicit presence of singular message-typed fields are
/// outside this check (ADR-0017 decision 4, driftsys/ridl#1215).
fn emit_struct(
    out: &mut String,
    packages: Packages,
    name: &str,
    def: &v2::StructDef,
    tuples: &mut Vec<InducedTuple>,
    names: &mut SymbolScope,
    imports: &mut BTreeSet<String>,
) -> Result<(), GenerateError> {
    names.claim(name, &format!("struct `{name}`"))?;
    let mut members = SymbolScope::message(name);
    out.push_str(&format!("\nmessage {name} {{\n"));
    for member in &def.members {
        match &member.member {
            Some(v2::struct_member::Member::Reserved(reserved)) => {
                out.push_str(&format!("  reserved {};\n", reserved.ordinal));
            }
            Some(v2::struct_member::Member::Field(field)) => {
                check_field_number(name, &field.name, field.ordinal)?;
                let field_name = ridl_ir::name::snake_case(&field.name);
                members.claim(
                    &field_name,
                    &format!("field `{}` of struct `{name}`", field.name),
                )?;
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
    // Compare C++ getter spellings separately from the proto-name claims.
    // Register every getter, then derived accessors, to catch either field order.
    let mut accessors = HashMap::new();
    for member in &def.members {
        let Some(v2::struct_member::Member::Field(field)) = &member.member else {
            continue;
        };
        let projected = ridl_ir::name::snake_case(&field.name);
        let getter = cpp_field_name(&projected);
        let source = &members.claimed[&projected];
        if let Some(previous) = accessors.insert(getter.clone(), source) {
            return Err(GenerateError {
                message: format!(
                    "protoc's C++ accessor `{getter}()` for {source} collides with \
                     the getter for {previous} in {}. Rename one of the fields \
                     so their C++ accessors differ.",
                    members.scope
                ),
            });
        }
    }
    for member in &def.members {
        let Some(v2::struct_member::Member::Field(field)) = &member.member else {
            continue;
        };
        let Some(ty) = &field.r#type else {
            continue;
        };
        let field_name = cpp_field_name(&ridl_ir::name::snake_case(&field.name));
        let accessor = if ty.optional {
            Some(format!("has_{field_name}"))
        } else if matches!(
            &ty.kind,
            Some(v2::field_type::Kind::Array(_) | v2::field_type::Kind::Map(_))
        ) {
            Some(format!("{field_name}_size"))
        } else {
            None
        };
        let source = &members.claimed[&ridl_ir::name::snake_case(&field.name)];
        if let Some(accessor) = accessor
            && let Some(previous) = accessors.insert(accessor.clone(), source)
        {
            return Err(GenerateError {
                message: format!(
                    "protoc's C++ accessor `{accessor}()` for {source} collides with \
                     the accessor for {previous} in {}. Rename one of the fields \
                     so their C++ accessors differ.",
                    members.scope
                ),
            });
        }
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
/// rather than emitted as a redefinition ([`SymbolScope`]).
fn emit_union(
    out: &mut String,
    packages: Packages,
    name: &str,
    def: &v2::UnionDef,
    names: &mut SymbolScope,
    imports: &mut BTreeSet<String>,
) -> Result<(), GenerateError> {
    names.claim(name, &format!("union `{name}`"))?;
    out.push_str(&format!("\nmessage {name} {{\n"));
    if !def.arms.is_empty() {
        let mut members = SymbolScope::message(name);
        members.claim(
            "value",
            "the `oneof value` wrapper every union message carries",
        )?;
        out.push_str("  oneof value {\n");
        for arm in &def.arms {
            check_field_number(name, &arm.name, arm.ordinal)?;
            let arm_name = ridl_ir::name::snake_case(&arm.name);
            members.claim(&arm_name, &format!("arm `{}` of union `{name}`", arm.name))?;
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
    let hint = format!("{owner}{}", type_name(&field.name));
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
                &format!("{hint}Element"),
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
                &format!("{hint}Value"),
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
/// name is also claimed in the package scope, because nothing keeps a field
/// path from mangling to a name the package already declares — `PointPair`
/// induced at `Point.pair` beside a declared `struct PointPair` — and that
/// too is a redefinition `protoc` rejects ([`SymbolScope`]).
fn emit_induced_tuples(
    out: &mut String,
    packages: Packages,
    tuples: &mut Vec<InducedTuple>,
    names: &mut SymbolScope,
    imports: &mut BTreeSet<String>,
) -> Result<(), GenerateError> {
    let mut seen: HashMap<String, v2::TupleType> = HashMap::new();
    let mut index = 0;
    while index < tuples.len() {
        let induced = tuples[index].clone();
        index += 1;
        if let Some(previous) = seen.get(&induced.name) {
            if *previous != induced.tuple {
                return Err(GenerateError {
                    message: format!(
                        "the generated message name {} is claimed by two different tuple \
                         types; a tuple generates a message named for the path that reaches \
                         it, and two different paths spelled one name here — rename a field \
                         so they differ.",
                        induced.name
                    ),
                });
            }
            continue;
        }
        seen.insert(induced.name.clone(), induced.tuple.clone());
        names.claim(
            &induced.name,
            "a message generated for a tuple, named for the field path that reaches it",
        )?;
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
        let hint = format!("{}Field{ordinal}", induced.name);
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
/// bracket with its optional step, the length bracket, and the `match`
/// pattern. The strings are canonical text already (ADR-0007 decision 9), so
/// they are joined, never reformatted.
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
/// The table's enum name and every member name are claimed in the package
/// scope ([`SymbolScope`]): a declared type named `<Interface>Ordinal`, an
/// interaction named `unspecified`, or two interactions whose names collide
/// after the transform would each emit a redefinition `protoc` rejects, so
/// each is refused instead.
fn emit_identity_tables(
    out: &mut String,
    package: &v2::Package,
    names: &mut SymbolScope,
) -> Result<(), GenerateError> {
    for shape in package.shapes() {
        let enum_name = format!("{}Ordinal", type_name(shape.name));
        let prefix = screaming_snake_case(&enum_name);
        names.claim(
            &enum_name,
            &format!(
                "the ordinal table generated for `{}` (ADR-0013 decision 3)",
                shape.name
            ),
        )?;

        out.push_str(&format!("\nenum {enum_name} {{\n"));
        let unspecified = format!("{prefix}_UNSPECIFIED");
        names.claim(
            &unspecified,
            &format!(
                "the `{unspecified} = 0` member synthesized for `{enum_name}` (ridl \
                 ordinals are 1-based)"
            ),
        )?;
        out.push_str(&format!("  {unspecified} = 0;\n"));

        for decl in &shape.interface.interactions {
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
                    let member = format!("{prefix}_{}", screaming_snake_case(&decl.name));
                    names.claim(
                        &member,
                        &format!("interaction `{}` of `{}`", decl.name, shape.name),
                    )?;
                    out.push_str(&format!("  {member} = {};\n", decl.ordinal));
                }
            }
        }
        out.push_str("}\n");
    }
    Ok(())
}
