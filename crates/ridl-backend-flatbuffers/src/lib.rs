//! IR v2 package to a FlatBuffers schema (ADR-0013
//! decision 2).
//!
//! The second wire backend. The emit ceiling is two tiers — the typl surface
//! and the interaction identity table — and nothing above them. No
//! `rpc_service`, no RPC envelopes, no store. Interaction-induced product
//! payloads are shape declarations, named by lowering.
//!
//! Seven rules here differ from the proto3 backend and are not interchangeable
//! with it: a union is isolated in a wrapper table because a native union
//! owns two id slots; a struct is always emitted as a `table` because a
//! FlatBuffers `struct` fabricates a value after a compatible append; enum
//! values are scoped to their enum rather than to the namespace, so no value
//! prefixing is emitted and no zero member is synthesized into the
//! declaration; a table field whose enum declares no zero-valued member
//! takes `= null`, because FlatBuffers gives every table field a default and
//! cannot mark a scalar or enum field required in any case; an optional
//! scalar or enum field takes `= null` as well, because that is the only way
//! the schema can state that such a field may be absent; a map becomes a
//! vector of generated entry tables with no `(key)` attribute, because
//! FlatBuffers has no map type and the attribute would oblige the producer
//! to sort a container typl §12.2 gives no ordering; and the name guard
//! models FlatBuffers' own scopes ([`Namespace`]), because proto3 scopes
//! enum values as namespace siblings and this target does not.
//!
//! A reference to a table of the package itself is written by its short name,
//! or fully qualified where a parent package's schema declares the same name
//! and no other package would capture the qualified spelling
//! ([`qualified_names`]).
//! A declaration named like a scalar keyword is qualified in every reference,
//! and where `flatc` cannot bind the qualified spelling the source is refused
//! ([`Packages::reference`]).
//! A reference that `flatc` would bind to a declaration of a third package is
//! written without the leading segments that the two package names share, and
//! where no spelling binds it the source is refused ([`binding`]).
//!
//! One source is refused for its value names: a field that would take
//! `= null` for an enum that declares a value named `null`, which `flatc`
//! rejects ([`push_field`]).

use std::collections::{BTreeSet, HashMap, HashSet};

use ridl_ir::codegen::{self, v1, wire};
use ridl_ir::projection::flatbuffers as projection;
use ridl_ir::v2;

mod binding;
mod contract;

pub use contract::Backend;

#[cfg(test)]
mod tests;

/// The generated FlatBuffers schema for one package.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Generated {
    pub fbs_source: String,
}

/// A failure to generate a schema from a package.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GenerateError {
    pub message: String,
}

/// A projection fact that could not be derived becomes this backend's own
/// error, message unchanged. `ridl_ir::projection::flatbuffers` refuses
/// exactly what this backend used to refuse itself — an ordinal of 0, a tuple
/// wider than a FlatBuffers id — and it says so in the same words, so moving
/// the derivation there changed no diagnostic a caller sees.
impl From<projection::ProjectionError> for GenerateError {
    fn from(error: projection::ProjectionError) -> Self {
        Self {
            message: error.message,
        }
    }
}

/// Generates the FlatBuffers schema for `package`, resolving foreign
/// references against `others` (ADR-0017 decision 1): a foreign named scalar
/// or enum set inlines exactly as a local one does — there is no declaration
/// to reference, so no include is ever emitted for one — while a foreign
/// struct, enum or union emits `include "<package>.fbs";` and is referenced
/// by its fully qualified `<package>.<Name>` ([`named_field_type`]). The
/// include block is collected into a `BTreeSet<String>` so it is
/// deterministic, and is written before the declarations are, into `body`,
/// so the set is complete before the include block is rendered — and the
/// include block itself is written before the `namespace` line, which is
/// what FlatBuffers requires.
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
    let qualified = qualified_names(&package.name, others);
    let emitted = emit_declarations(package, others, model, &qualified)?;
    let body = binding::bind_references(package, others, &emitted)?;

    let mut out = String::new();
    for include in &emitted.includes {
        out.push_str(&format!("include \"{include}\";\n"));
    }
    out.push_str(&format!("namespace {};\n", package.name));
    out.push_str(&body);
    Ok(Generated { fbs_source: out })
}

/// One schema below its `namespace` line, with the files it includes and the
/// namespace scope that holds the name of every declaration in it.
struct Emitted {
    body: String,
    includes: BTreeSet<String>,
    names: Namespace,
}

fn emit_declarations(
    package: &v2::Package,
    others: &[&v2::Package],
    model: &v1::Model,
    qualified: &HashSet<String>,
) -> Result<Emitted, GenerateError> {
    let original_count = package.decls.len();
    let package = wire::with_interaction_tuples(package, model, wire::Schema::FlatBuffers)
        .map_err(|message| GenerateError { message })?;
    let packages = Packages {
        package: &package,
        others,
        qualified,
    };
    let mut includes: BTreeSet<String> = BTreeSet::new();
    // One namespace scope spans both walks, because the identity tables are
    // namespace-level enums the same as the declared types: a declared type
    // named `<Interface>Ordinal` and the generated identity table for
    // `<Interface>` collide, and only a scope that has seen both can refuse
    // it. Declared names are registered before any generated name, so a
    // refusal always names the declaration as the first claimant.
    let mut names = Namespace::types(&package.name);
    claim_declared_names(&mut names, &package)?;

    let mut body = String::new();
    emit_structs(
        &mut body,
        packages,
        &mut names,
        &mut includes,
        original_count,
    )?;
    emit_identity_tables(&mut body, &package, &mut names)?;
    Ok(Emitted {
        body,
        includes,
        names,
    })
}

/// The names that the schema of `package` writes fully qualified where one of
/// its tables is referenced: each name that the schema of a parent package
/// declares ([`declared_names`]), except one that a capturing package declares
/// too.
///
/// `flatc` also looks a short name up in the parent namespaces. A parent of
/// `a.b.c` is `a` or `a.b`. A parent counts also where this schema does not
/// include it, because a third schema can include the parent's file before
/// this one.
///
/// `flatc` looks a dotted name up below those namespaces too, before it reads
/// it as written. So from `a.b` it reads `a.b.Z` in the packages `a.b.a.b` and
/// `a.a.b` first. These are the capturing packages: a parent's name, or this
/// package's, followed by `.` and this package's name. Where one declares the
/// name, the reference keeps the short spelling, and
/// [`binding::bind_references`] changes it where `flatc` binds it wrongly.
///
/// A name spelled like a scalar keyword does not use this set:
/// [`Packages::reference`] qualifies or refuses it.
fn qualified_names(package: &str, others: &[&v2::Package]) -> HashSet<String> {
    let is_parent = |name: &str| {
        package
            .strip_prefix(name)
            .is_some_and(|rest| rest.starts_with('.'))
    };
    let mut names = declared_names(others, is_parent);
    let captured = declared_names(others, |name| captures(name, package));
    names.retain(|name| !captured.contains(name));
    names
}

/// Whether `flatc`, resolving `package.Name` from the namespace `package`,
/// reads it in `other` first: `other` is `package`, or a parent of it, followed
/// by `.` and `package` ([`qualified_names`]).
fn captures(other: &str, package: &str) -> bool {
    other
        .strip_suffix(package)
        .and_then(|rest| rest.strip_suffix('.'))
        .is_some_and(|rest| {
            package
                .strip_prefix(rest)
                .is_some_and(|tail| tail.is_empty() || tail.starts_with('.'))
        })
}

/// Every name that the schemas of the packages of `others` that `select` takes
/// declare, the generated names included. A package that the backend refuses
/// has no schema and declares nothing. The names of a schema do not depend on
/// how it spells a reference, so each package is emitted here with an empty
/// set of qualified names. The refusal of [`Packages::reference`] applies
/// here too.
fn declared_names(others: &[&v2::Package], select: impl Fn(&str) -> bool) -> HashSet<String> {
    let none = HashSet::new();
    others
        .iter()
        .filter(|other| select(&other.name))
        .filter_map(|other| {
            emit_declarations(other, others, &codegen::lower(other, others), &none).ok()
        })
        .flat_map(|emitted| emitted.names.claimed.into_keys())
        .collect()
}

/// The package being generated, plus every other package it might
/// cross-reference — both read-only for the whole declaration walk, so they
/// travel together as one bundle rather than as two positional parameters
/// repeated at every call site (mirrors `ridl-backend-proto`'s `Packages`).
#[derive(Clone, Copy)]
struct Packages<'a> {
    package: &'a v2::Package,
    others: &'a [&'a v2::Package],
    /// [`qualified_names`] of `package`.
    qualified: &'a HashSet<String>,
}

impl Packages<'_> {
    /// How the schema writes a reference to the struct, enum or union `decl` of
    /// this package.
    ///
    /// A name spelled like a scalar keyword is qualified in every reference,
    /// because `flatc` reads the short name as the scalar (driftsys/ridl#1601,
    /// driftsys/ridl#1619). It is refused where `flatc` cannot bind `a.b.int`
    /// either: it cannot read a dotted name that starts with a scalar keyword or
    /// `string`, and it reads the name in a capturing package first
    /// ([`captures`]). It looks an enum up before a table, so only an enum of
    /// the name takes a reference to an enum, while an enum, a struct or a union
    /// takes a reference to a struct or a union. A named scalar and an enum set
    /// have no declaration of their name and take nothing.
    ///
    /// Any other enum keeps the short name: [`emit_enums_first`] puts it before
    /// the tables that use it, and `flatc` then finds that enum first. A struct
    /// or a union is written as [`Packages::local_table`] says.
    fn reference(self, decl: &v2::Decl) -> Result<String, GenerateError> {
        let name = &decl.name;
        if !is_fbs_scalar_keyword(name) {
            return Ok(match decl.kind {
                Some(v2::decl::Kind::EnumDef(_)) => name.clone(),
                _ => self.local_table(name),
            });
        }
        let package = &self.package.name;
        let first = package.split('.').next().unwrap_or_default();
        let enum_reference = matches!(decl.kind, Some(v2::decl::Kind::EnumDef(_)));
        let takes = |other: &v2::Decl| {
            other.name == *name
                && match other.kind {
                    Some(v2::decl::Kind::EnumDef(_)) => true,
                    Some(v2::decl::Kind::StructDef(_) | v2::decl::Kind::UnionDef(_)) => {
                        !enum_reference
                    }
                    _ => false,
                }
        };
        let capturing = self
            .others
            .iter()
            .find(|other| captures(&other.name, package) && other.decls.iter().any(takes));
        // `flatc` reads `string` as a type where it reads a scalar keyword.
        let reason = if is_fbs_scalar_keyword(first) || first == "string" {
            format!("flatc cannot read the qualified name `{package}.{name}`")
        } else if let Some(other) = capturing {
            format!(
                "package `{}` takes the qualified name `{package}.{name}`",
                other.name
            )
        } else {
            return Ok(format!("{package}.{name}"));
        };
        Err(GenerateError {
            message: format!(
                "package `{package}`: `{name}` cannot be referenced in the FlatBuffers schema: \
                 flatc reads the short name as the scalar `{name}`, and {reason}. Rename the \
                 declaration."
            ),
        })
    }

    /// How the schema writes a reference to the table `name` of this package: a
    /// struct's table, a union's wrapper table or a generated table.
    ///
    /// The short name is enough unless a parent package declares it. `flatc`
    /// then takes the parent's enum or union of that name before any table of
    /// this namespace, and the parent's table where this package's table is not
    /// yet declared (driftsys/ridl#1611). [`qualified_names`] holds the names
    /// that need the qualified spelling.
    fn local_table(self, name: &str) -> String {
        if self.qualified.contains(name) {
            format!("{}.{name}", self.package.name)
        } else {
            name.to_string()
        }
    }
}

/// Registers every declared name that becomes a FlatBuffers declaration: a
/// struct's table, an enum, and a union — whose wrapper table takes the
/// declared name ([`emit_union`]). A named scalar, an enum set or a constant
/// mints no declaration under its own name ([`emit_structs`]), so those names
/// stay free for a generated name to take. ADR-0019 decision 8 does not change
/// that: a named scalar's box is `<Name>Box`, a generated name claimed with the
/// other generated ones ([`emit_induced_tables`]), never `<Name>` itself.
fn claim_declared_names(names: &mut Namespace, package: &v2::Package) -> Result<(), GenerateError> {
    for decl in &package.decls {
        match &decl.kind {
            Some(v2::decl::Kind::StructDef(_)) => {
                names.claim(&decl.name, &format!("struct `{}`", decl.name))?;
            }
            Some(v2::decl::Kind::EnumDef(_)) => {
                names.claim(&decl.name, &format!("enum `{}`", decl.name))?;
            }
            Some(v2::decl::Kind::UnionDef(_)) => {
                names.claim(&decl.name, &format!("union `{}`", decl.name))?;
            }
            _ => {}
        }
    }
    Ok(())
}

/// One FlatBuffers name scope, tracking every name this backend emits into
/// it so a second claim on one name is refused before the target sees the
/// redefinition — ADR-0017 decision 4's totality obligation, modelled on
/// this target's scopes. They are not proto3's: the proto3 rule,
/// `ridl_ir::codegen::proto3_names`, registers enum values in its package
/// scope, because proto3 scopes them as siblings of their enum, and using it
/// here would over-refuse. Verified against `flatc`, FlatBuffers gives this backend
/// three scopes:
///
/// - the **namespace** — every table, struct, enum and union name shares one
///   space (`flatc`: "datatype already exists"). Declared names register
///   first ([`claim_declared_names`]), then every generated name: union
///   declarations ([`emit_union`]), entry and tuple tables
///   ([`emit_induced_tables`]), and identity-table enums
///   ([`emit_identity_tables`]).
/// - one **table's body** — its field names.
/// - one **enum's body** — its value names. Two enums may each declare a
///   value named `OK`, which is where FlatBuffers differs from proto3 and
///   why no value is prefixed ([`emit_enum`]).
struct Namespace {
    /// Named in the refusal: ``namespace `veh.common` ``, ``table `Payload` ``
    /// or ``enum `Gear` ``.
    scope: String,
    /// Each projected name, to the plain description of the construct that
    /// claimed it — quoted back when a second claim on the name is refused.
    claimed: HashMap<String, String>,
}

impl Namespace {
    /// The namespace scope: every type name in one package's schema.
    fn types(package: &str) -> Self {
        Self {
            scope: format!("namespace `{package}`"),
            claimed: HashMap::new(),
        }
    }

    /// One table's field-name scope.
    fn fields(table: &str) -> Self {
        Self {
            scope: format!("table `{table}`"),
            claimed: HashMap::new(),
        }
    }

    /// One enum's value-name scope.
    fn values(enum_name: &str) -> Self {
        Self {
            scope: format!("enum `{enum_name}`"),
            claimed: HashMap::new(),
        }
    }

    /// One union's member-name scope — the alias names, which the target
    /// scopes like an enum's values ([`emit_union`]).
    fn members(union_name: &str) -> Self {
        Self {
            scope: format!("union `{union_name}`"),
            claimed: HashMap::new(),
        }
    }

    /// Registers the FlatBuffers name that `source` — a plain description
    /// such as ``struct `Reading` `` — is about to emit. The second claim on
    /// one name is refused with an error naming both claimants.
    fn claim(&mut self, name: &str, source: &str) -> Result<(), GenerateError> {
        if let Some(previous) = self.claimed.insert(name.to_string(), source.to_string()) {
            return Err(GenerateError {
                message: format!(
                    "`{name}` is claimed twice in {}: once by {previous}, and again by \
                     {source}. FlatBuffers rejects a name declared twice in one scope, so \
                     rename one of the two so their projected names differ.",
                    self.scope
                ),
            });
        }
        Ok(())
    }
}

/// A dotted address becomes one CamelCase FlatBuffers identifier:
/// `corpus.baseline.Hvac` gives `CorpusBaselineHvac`. A named interface has
/// no dots, so its name passes through unchanged.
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

/// Tier 1 (ADR-0013 decision 2): walks every top-level declaration, emitting
/// a `table` for each struct ([`emit_struct`]), an `enum` for each typl enum
/// ([`emit_enum`]), and a union declaration plus its wrapper table for each
/// union ([`emit_union`]). A named scalar and an enum set inline at each use
/// site instead of becoming a declaration of their own, the same as in
/// `ridl-backend-proto`'s tier 1, and a constant is never emitted (ADR-0013
/// decision 5).
///
/// **Every declaration that projects a type is rooted somewhere**, though
/// (ADR-0019 decision 8): a named scalar, an enum and an enum set each gain a
/// box table `<Name>Box` ([`push_root_box`]), so a payload of one of those
/// kinds has a root a buffer can carry. They still inline at a field position;
/// the box is the root form, not the field form.
///
/// The walk collects the tables a container field induces — a map's entry
/// table and a tuple's positional table — and the boxes, all of which are
/// emitted after the declarations that reached them
/// ([`emit_induced_tables`]).
///
/// The declarations keep their source order, with one exception: an enum that
/// a struct declared before it needs is written before that struct's table
/// ([`emit_enums_first`]).
fn emit_structs(
    out: &mut String,
    packages: Packages,
    names: &mut Namespace,
    includes: &mut BTreeSet<String>,
    original_count: usize,
) -> Result<(), GenerateError> {
    let mut induced: Vec<Induced> = Vec::new();
    // The enums a table needed before their own place in the walk.
    let mut moved: HashSet<&str> = HashSet::new();
    for (index, decl) in packages.package.decls.iter().enumerate() {
        match &decl.kind {
            Some(v2::decl::Kind::StructDef(def)) => {
                if index < original_count {
                    let later = &packages.package.decls[index + 1..];
                    emit_enums_first(out, def, later, &mut moved)?;
                    emit_struct(out, packages, &decl.name, def, &mut induced, includes)?;
                } else {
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
                    emit_tuple_table(out, packages, &decl.name, &tuple, &mut induced, includes)?;
                }
            }
            Some(v2::decl::Kind::EnumDef(def)) => {
                if !moved.contains(decl.name.as_str()) {
                    emit_enum(out, &decl.name, def)?;
                }
            }
            Some(v2::decl::Kind::UnionDef(def)) => {
                emit_union(
                    out,
                    packages,
                    &decl.name,
                    def,
                    names,
                    &mut induced,
                    includes,
                )?;
            }
            _ => {}
        }
        if matches!(
            projection::root_table(decl),
            Some(projection::RootTable::Box)
        ) {
            push_root_box(packages, decl, &mut induced, includes)?;
        }
    }
    emit_induced_tables(out, packages, &mut induced, names, includes)?;
    Ok(())
}

/// Writes each enum of `later`, the declarations after a struct, that types a
/// field of the struct, directly or as an array element. `flatc` accepts a
/// forward reference to a table but not to an enum, so such an enum is written
/// before the table (driftsys/ridl#1600). The other enums keep their place.
///
/// No other position needs this: a tuple, a map entry and a union arm box are
/// tables written after every declaration ([`emit_induced_tables`]), and the
/// enum of another package comes from an `include`.
fn emit_enums_first<'a>(
    out: &mut String,
    def: &v2::StructDef,
    later: &'a [v2::Decl],
    moved: &mut HashSet<&'a str>,
) -> Result<(), GenerateError> {
    let needed: HashSet<&str> = def
        .members
        .iter()
        .filter_map(|member| match member.member.as_ref()? {
            v2::struct_member::Member::Field(field) => field.r#type.as_ref(),
            v2::struct_member::Member::Reserved(_) => None,
        })
        .filter_map(|ty| match ty.kind.as_ref()? {
            v2::field_type::Kind::Array(array) => array.element.as_ref()?.kind.as_ref(),
            kind => Some(kind),
        })
        .filter_map(|kind| match kind {
            v2::field_type::Kind::Named(reference) => Some(reference.as_str()),
            _ => None,
        })
        .collect();
    for decl in later {
        if let Some(v2::decl::Kind::EnumDef(def)) = &decl.kind
            && needed.contains(decl.name.as_str())
            && moved.insert(&decl.name)
        {
            emit_enum(out, &decl.name, def)?;
        }
    }
    Ok(())
}

/// The box table a named scalar, an enum or an enum set is rooted in
/// (ADR-0019 decision 8): `table <Name>Box { value: <resolved type> (id: 0); }`.
///
/// A FlatBuffers root is a table, and these three kinds each inline to a bare
/// scalar or an enum reference at a field position, so none of them had a root
/// at all before decision 8 — which is what left a named scalar or an enum
/// payload with no codec to name (driftsys/ridl#470). The box is written for
/// **every** such declaration, whether or not an interaction carries it: a
/// projection that depended on which interactions exist would not be total
/// over the IR (ADR-0016 decision 6), and an unreferenced box table costs
/// nothing.
///
/// The wrapped field is resolved by [`named_field_type`] exactly as an
/// ordinary field would be — its scalar or qualified name, its `= null`
/// default when decision 6 calls for one, its constraint comment — which is
/// the same call decision 2's arm box goes through, and the same box table
/// [`emit_box_table`] then writes. The name is claimed in the namespace scope
/// along with every other generated name, so `<Name>Box` colliding with a
/// declared `NameBox` is refused ([`Namespace`], decision 5).
fn push_root_box(
    packages: Packages,
    decl: &v2::Decl,
    induced: &mut Vec<Induced>,
    includes: &mut BTreeSet<String>,
) -> Result<(), GenerateError> {
    let (type_text, needs_null_default, comment) =
        named_field_type(packages, &decl.name, "value", &decl.name, includes)?;
    induced.push(Induced {
        name: format!("{}Box", decl.name),
        kind: InducedKind::Box {
            type_text,
            needs_null_default,
            comment,
        },
        claim: "a box table generated as the root of a named scalar, an enum or an enum set",
    });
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

/// One enum as one FlatBuffers `enum` (typl §8): values keep their explicitly
/// assigned numbers, unprefixed and in declaration order, because FlatBuffers
/// scopes an enum's values inside the enum rather than as siblings of it —
/// two typl enums in one package may each declare a value named `OK` without
/// conflict, unlike proto3. A `Reserved` retired value ([`v2::EnumDef::reserved`])
/// contributes nothing: FlatBuffers has no `reserved` construct for an enum
/// declaration.
///
/// The underlying type is fixed `int` (int32). `EnumValue.value` is `int64` in
/// the IR, but TYPL-225 limits declared values to int32. Narrowing to the
/// smallest type that fits the declared values would
/// make the underlying type a function of those values — a later value could
/// then widen it, which is a wire change under an otherwise compatible edit.
///
/// Each value name is claimed in the enum's own scope ([`Namespace`]): typl
/// source cannot declare one name twice, but IR handed to this backend
/// directly can, and the target rejects the repeat.
fn emit_enum(out: &mut String, name: &str, def: &v2::EnumDef) -> Result<(), GenerateError> {
    let mut values = Namespace::values(name);
    out.push_str(&format!(
        "\n{}\nenum {name} : int {{\n",
        strictness_comment(def.open)
    ));
    for value in &def.values {
        i32::try_from(value.value).map_err(|_| GenerateError {
            message: format!(
                "value `{}` of enum `{name}` is outside int32: {}",
                value.name, value.value
            ),
        })?;
        values.claim(
            &value.name,
            &format!("value `{}` of enum `{name}`", value.name),
        )?;
        out.push_str(&format!("  {} = {},\n", value.name, value.value));
    }
    out.push_str("}\n");
    Ok(())
}

/// One union as two declarations (typl §10): `union <Name>Union` listing the
/// arms, and the wrapper `table <Name>` holding it — the declared name goes
/// to the wrapper, because the wrapper is what a field position references
/// ([`named_field_type`]).
///
/// The wrapper exists because a native union owns TWO id slots: a union
/// field declared `(id: N)` puts its hidden `_type` discriminant at `N - 1`
/// and the value at `N`. A native union placed in an ordinal-owned slot
/// would therefore shift every later field's id, and `flatc` refuses the
/// schema ("field id's must be consecutive from 0"). The wrapper takes one
/// slot in its parent and keeps the union's two inside its own id space,
/// where contiguity binds nothing else — so the value field is `(id: 1)`,
/// not 0, because the implicit `_type` takes 0 (verified against `flatc`
/// 25.12.19).
///
/// Every arm is emitted with FlatBuffers union alias syntax —
/// `member: Type` — accepted by both `flatc` 25.12.19 and `planus`, so the
/// form stays inside the validity oracle. The member name is the typl arm
/// name through the pinned transform, not the type name, which keeps two
/// arms sharing one type distinct — a union listing one type twice without
/// aliases is refused by the target ("enum value already exists"). The
/// member names are claimed in the union's own scope ([`Namespace`]),
/// because the target scopes them like an enum's values and two arm names
/// colliding under the transform would emit that same redefinition —
/// ADR-0017 decision 5 places this guard in the backend. Each arm's target
/// type is resolved through [`union_arm_type`] before any of this, the same
/// resolver a struct field uses, so a foreign struct or union arm registers
/// its include and is referenced by its qualified name rather than spliced
/// in as `arm.type_ref` verbatim; a named-scalar, enum, or enum-set arm gets
/// a generated wrapper table ([`union_arm_type`]), added to `induced` and
/// emitted alongside the tuple and map-entry tables ([`emit_induced_tables`]).
///
/// A hand-rolled discriminant-plus-arms table is not an alternative: it
/// cannot hold typl §10's guarantee that exactly one arm is active, because
/// nothing ties the discriminant to the arm that is set. A retired arm
/// ([`v2::UnionDef::reserved`]) contributes nothing to the union list, the
/// same as a retired value in [`emit_enum`].
fn emit_union(
    out: &mut String,
    packages: Packages,
    name: &str,
    def: &v2::UnionDef,
    names: &mut Namespace,
    induced: &mut Vec<Induced>,
    includes: &mut BTreeSet<String>,
) -> Result<(), GenerateError> {
    let union_name = format!("{name}Union");
    names.claim(
        &union_name,
        &format!("the union declaration generated for union `{name}`"),
    )?;
    let mut members = Namespace::members(&union_name);
    let mut arms: Vec<String> = Vec::new();
    for arm in &def.arms {
        let type_text = union_arm_type(packages, name, arm, induced, includes)?;
        let member = ridl_ir::name::snake_case(&arm.name);
        members.claim(&member, &format!("arm `{}` of union `{name}`", arm.name))?;
        arms.push(format!("{member}: {type_text}"));
    }
    out.push_str(&format!("\nunion {union_name} {{ {} }}\n", arms.join(", ")));
    out.push_str(&format!(
        "\ntable {name} {{\n  value: {union_name} (id: {});\n}}\n",
        projection::UNION_WRAPPER_VALUE_ID
    ));
    Ok(())
}

/// Resolves one union arm's target — local or foreign, through
/// [`resolve_reference`], the same lookup [`named_field_type`] uses — to the
/// FlatBuffers name the union list references.
///
/// A struct or union arm resolves directly to its own table — a struct's
/// table, or the target union's wrapper table — qualified `pkg.Name` with
/// `includes` gaining `pkg.fbs` when foreign ([`qualified_type_name`]),
/// exactly as a struct field's reference is.
///
/// A named scalar, an enum, or an enum set has no table of its own: each
/// inlines to a bare scalar at an ordinary field position
/// ([`named_field_type`]), and a FlatBuffers union member must be a table.
/// Rather than refuse the arm — typl §10 permits any named type here, and a
/// named scalar is a named type, so refusing made a large class of legal
/// typl unprojectable on this target — a one-field wrapper table is
/// generated: `table <Union><Arm>Box { value: <resolved type> (id: 0); }`,
/// the same idiom [`emit_union`] already uses to isolate the union itself.
/// The wrapped field's type, `= null` default and constraint comment are
/// resolved by [`named_field_type`] exactly as an ordinary field's would be
/// — a foreign enum arm registers its include through that same call. The
/// wrapper is collected into `induced` and emitted after the declaration
/// walk, alongside the tuple and map-entry tables ([`emit_induced_tables`]),
/// and claimed in the namespace scope there the same way theirs are — a
/// generated box name colliding with a declared type is still refused.
///
/// An unresolvable arm target is refused by [`resolve_reference`] itself,
/// naming the union and the arm; any other declaration kind (a constant, an
/// interaction) is refused here, since typl §10 never puts one behind a
/// union arm.
fn union_arm_type(
    packages: Packages,
    union_name: &str,
    arm: &v2::UnionArm,
    induced: &mut Vec<Induced>,
    includes: &mut BTreeSet<String>,
) -> Result<String, GenerateError> {
    let (decl, foreign_package) =
        resolve_reference(packages, union_name, &arm.name, &arm.type_ref)?;
    match &decl.kind {
        Some(v2::decl::Kind::StructDef(_)) | Some(v2::decl::Kind::UnionDef(_)) => {
            qualified_type_name(packages, decl, foreign_package, includes)
        }
        Some(v2::decl::Kind::TypeDef(_))
        | Some(v2::decl::Kind::EnumDef(_))
        | Some(v2::decl::Kind::EnumSetDef(_)) => {
            let (type_text, needs_null_default, comment) =
                named_field_type(packages, union_name, &arm.name, &arm.type_ref, includes)?;
            let box_name = format!("{union_name}{}Box", type_name(&arm.name));
            let reference = packages.local_table(&box_name);
            induced.push(Induced {
                name: box_name,
                kind: InducedKind::Box {
                    type_text,
                    needs_null_default,
                    comment,
                },
                claim: "a wrapper table generated for a union arm whose target is not itself a \
                        table",
            });
            Ok(reference)
        }
        _ => Err(GenerateError {
            message: format!(
                "union `{union_name}` arm `{}` is typed by `{}`, a declaration kind this \
                 tier does not project yet.",
                arm.name, arm.type_ref
            ),
        }),
    }
}

/// One struct as one FlatBuffers `table`, one field per member, its `id` the
/// typl ordinal minus one — FlatBuffers ids start at 0, typl ordinals at 1
/// (typl §7.4). A field name goes through the pinned transform
/// ([`ridl_ir::name::snake_case`]). A `Reserved` member holds its ordinal's
/// slot as a placeholder field marked `deprecated`, so a later id never moves
/// onto it; the placeholder's declared type is inert, because a deprecated
/// field generates no accessor, so `ubyte` is used regardless of what was
/// retired.
///
/// **`def.fixed_layout` is read nowhere in this function.** typl Appendix D
/// permits a struct whose fields are all fixed-width and non-optional to be
/// emitted as a FlatBuffers `struct` instead — inline, zero indirection.
/// This backend never takes that allowance: appending a struct field is a
/// compatible change in typl, and a FlatBuffers `struct` reads past what an
/// older writer wrote after such an append, fabricating a value from padding,
/// rather than reporting the new field absent — which makes ADR-0016
/// decision 6 property 3 unsatisfiable, and silently. A `table` reports the
/// field correctly absent, so every struct is emitted as one, whatever
/// `fixed_layout` says.
///
/// A field's projected name is claimed in the table's own scope
/// ([`Namespace`]): two source names colliding under the pinned transform
/// would emit a field redefinition the target rejects. The retired-slot
/// placeholders claim their names too — a live field spelling
/// `reserved_<N>` after the transform is the same redefinition. A table a
/// field's type induces — a map's entry table, a tuple's positional table —
/// is collected into `induced` under the name `<Owner><Field>` in CamelCase,
/// and emitted after the declaration walk ([`emit_induced_tables`]).
fn emit_struct(
    out: &mut String,
    packages: Packages,
    name: &str,
    def: &v2::StructDef,
    induced: &mut Vec<Induced>,
    includes: &mut BTreeSet<String>,
) -> Result<(), GenerateError> {
    let mut fields = Namespace::fields(name);
    let layout = projection::struct_table(name, def)?;
    let members: Vec<&v2::struct_member::Member> = def
        .members
        .iter()
        .filter_map(|member| member.member.as_ref())
        .collect();
    // One slot per member, in the same order: `struct_table` walks the same
    // list and skips the same empty members. Checked rather than assumed,
    // because `zip` truncates silently and would emit a short table if the
    // two ever stopped agreeing.
    if layout.slots.len() != members.len() {
        return Err(GenerateError {
            message: format!(
                "`{name}` carries {} struct members but the projection gives {} slots.",
                members.len(),
                layout.slots.len()
            ),
        });
    }
    out.push_str(&format!("\ntable {name} {{\n"));
    for (slot, member) in layout.slots.iter().zip(members) {
        let id = slot.id;
        match member {
            v2::struct_member::Member::Field(field) => {
                let field_name = ridl_ir::name::snake_case(&field.name);
                fields.claim(
                    &field_name,
                    &format!("field `{}` of struct `{name}`", field.name),
                )?;
                let ty = field.r#type.as_ref().ok_or_else(|| GenerateError {
                    message: format!("{name}.{} carries no type in the IR.", field.name),
                })?;
                let hint = format!("{name}{}", type_name(&field.name));
                let (type_text, needs_null_default, comment) =
                    resolve_field_type(packages, name, &field.name, &hint, ty, induced, includes)?;
                push_field(
                    out,
                    packages,
                    name,
                    &field_name,
                    &type_text,
                    needs_null_default,
                    comment,
                    id,
                )?;
            }
            v2::struct_member::Member::Reserved(reserved) => {
                let placeholder = format!("reserved_{}", reserved.ordinal);
                fields.claim(
                    &placeholder,
                    &format!(
                        "the placeholder holding retired ordinal {} of struct `{name}`",
                        reserved.ordinal
                    ),
                )?;
                out.push_str(&format!("  {placeholder}: ubyte (id: {id}, deprecated);\n"));
            }
        }
    }
    out.push_str("}\n");
    Ok(())
}

/// One table field line: the constraint comment on its own line above when
/// the resolved type carries one, then `name: type (id: N);` with `= null`
/// between the type and the id clause when the field calls for it. Shared by
/// the declared tables ([`emit_struct`]) and the generated ones
/// ([`emit_tuple_table`], [`emit_entry_table`]), whose fields are ordinary
/// table fields.
///
/// A field that takes `= null` for an enum declaring a value named `null` is
/// refused: `flatc` reads `null` there as the marker and rejects the clash
/// with the value name. The name is not escaped, because the schema's names
/// are the pinned ones (ADR-0016). The check is made here, the one place that
/// writes `= null`, so an enum is refused only where the schema would hold
/// such a field.
#[allow(clippy::too_many_arguments)]
fn push_field(
    out: &mut String,
    packages: Packages,
    table: &str,
    field_name: &str,
    type_text: &str,
    needs_null_default: bool,
    comment: Option<String>,
    id: u32,
) -> Result<(), GenerateError> {
    // A bare scalar keyword is always a scalar here, also where an enum has
    // that name: [`Packages::reference`] qualifies every reference to it. A
    // qualified name of this package resolves by its short name.
    let reference = type_text
        .strip_prefix(&packages.package.name)
        .and_then(|rest| rest.strip_prefix('.'))
        .filter(|name| is_fbs_scalar_keyword(name))
        .unwrap_or(type_text);
    if needs_null_default
        && !is_fbs_scalar_keyword(type_text)
        && let Ok((decl, _)) = resolve_reference(packages, table, field_name, reference)
        && let Some(v2::decl::Kind::EnumDef(def)) = &decl.kind
        && def.values.iter().any(|value| value.name == "null")
    {
        return Err(GenerateError {
            message: format!(
                "package `{}`: value `null` of enum `{reference}` cannot be in the FlatBuffers \
                 schema: field `{table}.{field_name}` of the schema takes `= null`, and flatc \
                 rejects `= null` on a field of an enum that declares a value named `null`. \
                 Rename the value.",
                packages.package.name
            ),
        });
    }
    if let Some(comment) = comment {
        out.push_str(&format!("  {comment}\n"));
    }
    // Two rules set the marker. `flatc` refuses a field whose implicit
    // default of 0 is not a member of its enum, whether or not the typl
    // field is optional, so such a field takes `= null` (ADR-0019 decision
    // 6). An optional scalar or enum field takes it too, because it is the
    // only way the schema states that the field may be absent (decision 9).
    let default_clause = if needs_null_default { " = null" } else { "" };
    out.push_str(&format!(
        "  {field_name}: {type_text}{default_clause} (id: {id});\n"
    ));
    Ok(())
}

/// Whether `flatc` reads `type_text` as one of its built-in scalar types, even
/// when the schema also declares a type of that name.
fn is_fbs_scalar_keyword(type_text: &str) -> bool {
    matches!(
        type_text,
        "bool"
            | "byte"
            | "ubyte"
            | "short"
            | "ushort"
            | "int"
            | "uint"
            | "float"
            | "long"
            | "ulong"
            | "double"
            | "int8"
            | "uint8"
            | "int16"
            | "uint16"
            | "int32"
            | "uint32"
            | "int64"
            | "uint64"
            | "float32"
            | "float64"
    )
}

/// The FlatBuffers type at one field position — tier 1's typl surface: a
/// bare primitive resolves directly ([`fbs_primitive`]); a named-type
/// reference resolves through [`resolve_reference`] and then
/// [`named_decl_type`], the two halves of [`named_field_type`], so that the
/// resolved declaration is in hand for the optional rule; an array is `[T]`; a map
/// is a vector of a generated entry table ([`emit_entry_table`]); and a
/// tuple induces a positional table ([`emit_tuple_table`]). A stream is
/// refused: tier 1 covers the typl surface only (ADR-0013 decision 2).
///
/// `hint` is the CamelCase name a table induced at this exact position would
/// take: `<OwnerType><FieldName>` at the field itself, extended with
/// `Element` for an array element, `Key`/`Value` for a map's positions and
/// `Field<N>` for a tuple field — so a generated name always spells the path
/// that reached it. An induced table is pushed onto `induced` and emitted
/// after the declaration walk ([`emit_induced_tables`]).
///
/// The middle element of the result is whether the field needs an explicit
/// `= null` default: a field typed by an enum with no zero member (ADR-0019
/// decision 6), and an optional field holding a scalar or an enum (decision
/// 9) — see [`push_field`]. At a vector-element position it is dropped,
/// never forwarded: only a table field carries a default in FlatBuffers, and
/// a vector element must not inherit one.
fn resolve_field_type(
    packages: Packages,
    owner: &str,
    field_name: &str,
    hint: &str,
    ty: &v2::FieldType,
    induced: &mut Vec<Induced>,
    includes: &mut BTreeSet<String>,
) -> Result<(String, bool, Option<String>), GenerateError> {
    let position = resolve_type_position(packages, owner, field_name, hint, ty, induced, includes)?;
    Ok((
        position.type_text,
        position.needs_null_default || (ty.optional && position.holds_a_default),
        position.comment,
    ))
}

/// One resolved type position, before ADR-0019 decision 9's optional rule is
/// applied to it.
struct Position {
    type_text: String,
    /// The `= null` decision 6 calls for: an enum with no zero member.
    needs_null_default: bool,
    /// Whether the position holds a FlatBuffers scalar or an enum — the two
    /// kinds a FlatBuffers default applies to (decision 9). A string, a bytes
    /// vector, a table, a union and a vector are offsets: a writer writes
    /// them or leaves them out, and no default stands in for an absent one,
    /// so an optional field of those kinds needs no marker. A scalar or an
    /// enum field is different: a conforming writer omits it when it equals
    /// its default, so without `= null` an absent optional field and a
    /// present one at its default are one reading for every reader following
    /// the schema.
    holds_a_default: bool,
    comment: Option<String>,
}

impl Position {
    /// A position whose resolved text is all that is known about it: it
    /// holds a default exactly when that text is a FlatBuffers scalar.
    fn scalar_or_offset(type_text: String, comment: Option<String>) -> Self {
        let holds_a_default = is_fbs_scalar(&type_text);
        Position {
            type_text,
            needs_null_default: false,
            holds_a_default,
            comment,
        }
    }

    /// A position that is an offset: a vector, a table or a union.
    fn offset(type_text: String, comment: Option<String>) -> Self {
        Position {
            type_text,
            needs_null_default: false,
            holds_a_default: false,
            comment,
        }
    }
}

/// Whether a resolved type text is a FlatBuffers scalar rather than a string
/// or a bytes vector, for the kinds [`fbs_primitive`] and [`fbs_scalar`]
/// spell.
fn is_fbs_scalar(type_text: &str) -> bool {
    !matches!(type_text, "string" | "[ubyte]")
}

/// [`resolve_field_type`] before the optional rule: the type text, the `= null`
/// ADR-0019 decision 6 calls for, whether the position holds a default, and
/// the constraint comment.
fn resolve_type_position(
    packages: Packages,
    owner: &str,
    field_name: &str,
    hint: &str,
    ty: &v2::FieldType,
    induced: &mut Vec<Induced>,
    includes: &mut BTreeSet<String>,
) -> Result<Position, GenerateError> {
    match ty.kind.as_ref() {
        Some(v2::field_type::Kind::Primitive(primitive)) => Ok(Position::scalar_or_offset(
            fbs_primitive(*primitive).to_string(),
            None,
        )),
        // An inline constrained scalar, e.g. `integer [0..100]` (typl §5.2,
        // Appendix B) — the anonymous counterpart of a named scalar. It has
        // no name of its own to comment with, so — mirroring
        // `ridl-backend-proto`'s `InlineScalar` arm — it resolves to its
        // scalar with no comment, unlike a named scalar reference
        // ([`named_decl_type`]), which comments the constraint under the
        // name that carries it.
        Some(v2::field_type::Kind::InlineScalar(td)) => {
            Ok(Position::scalar_or_offset(fbs_scalar(td).to_string(), None))
        }
        Some(v2::field_type::Kind::Named(reference)) => {
            let (decl, foreign_package) =
                resolve_reference(packages, owner, field_name, reference)?;
            let holds_a_default = match &decl.kind {
                Some(v2::decl::Kind::TypeDef(td)) => is_fbs_scalar(fbs_scalar(td)),
                Some(v2::decl::Kind::EnumDef(_)) | Some(v2::decl::Kind::EnumSetDef(_)) => true,
                _ => false,
            };
            let (type_text, needs_null_default, comment) = named_decl_type(
                packages,
                decl,
                foreign_package,
                owner,
                field_name,
                reference,
                includes,
            )?;
            Ok(Position {
                type_text,
                needs_null_default,
                holds_a_default,
                comment,
            })
        }
        Some(v2::field_type::Kind::Array(array)) => {
            let element = array.element.as_ref().ok_or_else(|| GenerateError {
                message: format!(
                    "{owner}.{field_name} declares an array with no element type in the IR."
                ),
            })?;
            // FlatBuffers has no vector of vectors, and both of these would
            // emit one: a nested array directly, and a map because a map is
            // itself projected as a vector of entry tables. Checked here so
            // neither rejection reaches the target as a schema it must
            // refuse (ADR-0017 decision 4's totality obligation).
            match element.kind.as_ref() {
                Some(v2::field_type::Kind::Array(_)) => {
                    return Err(GenerateError {
                        message: format!(
                            "{owner}.{field_name} is an array of arrays, which FlatBuffers \
                             cannot carry — a vector's element cannot itself be a vector. \
                             Wrap the inner array in a struct."
                        ),
                    });
                }
                Some(v2::field_type::Kind::Map(_)) => {
                    return Err(GenerateError {
                        message: format!(
                            "{owner}.{field_name} is an array of maps, which FlatBuffers \
                             cannot carry — a map is projected as a vector of entry tables, \
                             and a vector's element cannot itself be a vector. Wrap the map \
                             in a struct."
                        ),
                    });
                }
                _ => {}
            }
            // The element's `= null` marker is dropped, never forwarded: a
            // vector element carries no per-element default — only a table
            // field does. So the element is resolved without the optional
            // rule, and its `needs_null_default` is not read.
            let Position {
                type_text: element_text,
                comment,
                ..
            } = resolve_type_position(
                packages,
                owner,
                field_name,
                &format!("{hint}Element"),
                element,
                induced,
                includes,
            )?;
            // The kind checks above cannot see an element that *resolves*
            // to a vector: `bytes` — bare or behind a named scalar — maps
            // to `[ubyte]` ([`fbs_primitive`], [`fbs_scalar`]), so the
            // resolved text is checked too.
            if element_text.starts_with('[') {
                return Err(GenerateError {
                    message: format!(
                        "{owner}.{field_name} is an array whose element resolves to \
                         `{element_text}`, itself a FlatBuffers vector — a vector's \
                         element cannot be a vector. Wrap the element in a struct."
                    ),
                });
            }
            Ok(Position::offset(format!("[{element_text}]"), comment))
        }
        Some(v2::field_type::Kind::Map(map)) => {
            let entry_name = format!("{hint}Entry");
            let reference = packages.local_table(&entry_name);
            induced.push(Induced {
                name: entry_name,
                kind: InducedKind::Entry(map.as_ref().clone()),
                claim: "an entry table generated for a map, named for the field path that \
                        reaches it",
            });
            Ok(Position::offset(format!("[{reference}]"), None))
        }
        Some(v2::field_type::Kind::Tuple(tuple)) => {
            induced.push(Induced {
                name: hint.to_string(),
                kind: InducedKind::Tuple(tuple.clone()),
                claim: "a table generated for a tuple, named for the field path that reaches it",
            });
            Ok(Position::offset(packages.local_table(hint), None))
        }
        _ => Err(GenerateError {
            message: format!(
                "{owner}.{field_name} uses a field type this tier does not project yet."
            ),
        }),
    }
}

/// Resolves `reference` — a same-package bare `Name` or a cross-package fully
/// qualified `pkg.Name` (`ridl_ir::v2::referenced_packages`'s doc comment
/// states the canonical form) — to its declaration, and the crossed
/// package's name when the reference was foreign. Shared by
/// [`named_field_type`], [`union_arm_type`] and the `Named` arm of
/// [`resolve_field_type`], which resolves first and then calls
/// [`named_decl_type`]: a field position and a union arm each name a
/// declaration the same way, and only what they do with the result differs.
/// A foreign lookup walks `packages.others` for a package
/// named `referenced_package` holding a declaration named `member`; a
/// same-package lookup walks `packages.package` directly. Either miss is
/// refused with a `GenerateError` naming `owner`, `member_name` and the
/// unresolved reference, rather than left for the caller to notice.
fn resolve_reference<'p, 'r>(
    packages: Packages<'p>,
    owner: &str,
    member_name: &str,
    reference: &'r str,
) -> Result<(&'p v2::Decl, Option<&'r str>), GenerateError> {
    match reference.rsplit_once('.') {
        Some((referenced_package, member)) => packages
            .others
            .iter()
            .find(|candidate| candidate.name == referenced_package)
            .and_then(|candidate| candidate.decls.iter().find(|decl| decl.name == member))
            .map(|decl| (decl, Some(referenced_package)))
            .ok_or_else(|| GenerateError {
                message: format!(
                    "{owner}.{member_name} references `{reference}`, which cannot be \
                     resolved — no package `{referenced_package}` with a declaration \
                     named `{member}` was given to this backend."
                ),
            }),
        None => packages
            .package
            .decls
            .iter()
            .find(|decl| decl.name == *reference)
            .map(|decl| (decl, None))
            .ok_or_else(|| GenerateError {
                message: format!(
                    "{owner}.{member_name} references `{reference}`, which is not a \
                     declaration of this package."
                ),
            }),
    }
}

/// A resolved named-type reference at a field position. A named scalar
/// inlines to its FlatBuffers scalar and an enum set inlines to an integer —
/// **whether the reference is local or foreign** (ADR-0017 decision 1),
/// because neither ever becomes a declaration of its own for another file to
/// include ([`fbs_scalar`], [`constraint_comment`], [`enum_set_field_type`]).
/// `ridl.std` is not a special case of this: every one of its members is a
/// named scalar (typl reference Appendix A), so it always takes this same
/// inlining path.
///
/// A struct, enum or union reference names the table, enum or wrapper table
/// it becomes — a struct as its table ([`emit_struct`]), an enum as its own
/// declared name ([`emit_enum`]), a union as its wrapper table's declared
/// name ([`emit_union`]) — and each of those three is qualified
/// `pkg.Name` when foreign, with `includes` gaining `pkg.fbs`
/// ([`qualified_type_name`]): they are the only typl kinds this backend gives
/// a declaration of their own, so they are the only case an include is
/// needed. An enum reference also reports whether the field needs `= null`:
/// `flatc` requires every table field to carry a default, and refuses one
/// whose implicit default of 0 is not a member of the referenced enum — so
/// this is true exactly when the enum declares no zero-valued member.
///
/// A reference is cross-package exactly when it carries a `.` — the IR's
/// canonical form gives a cross-package reference as the fully qualified
/// `pkg.Name` and a same-package one as the bare `Name`, never an include
/// alias (`ridl_ir::v2::referenced_packages`'s doc comment). Resolution
/// itself — same-package in `packages.package`, cross-package in
/// `packages.others` — is [`resolve_reference`], shared with
/// [`union_arm_type`]: which package a reference is resolved in front of does
/// not change with what use it is put to afterward. A foreign reference
/// `others` cannot resolve — no package by that name is present, or it holds
/// no declaration by that name — is refused rather than emitted as a name
/// `flatc` would then fail to resolve.
///
/// Any other declaration kind is refused: only a named scalar, struct, enum,
/// enum set or union is projected from a field position yet.
fn named_field_type(
    packages: Packages,
    owner: &str,
    field_name: &str,
    reference: &str,
    includes: &mut BTreeSet<String>,
) -> Result<(String, bool, Option<String>), GenerateError> {
    let (decl, foreign_package) = resolve_reference(packages, owner, field_name, reference)?;
    named_decl_type(
        packages,
        decl,
        foreign_package,
        owner,
        field_name,
        reference,
        includes,
    )
}

/// [`named_field_type`] once the reference is resolved, for a caller that
/// has already resolved it.
fn named_decl_type(
    packages: Packages,
    decl: &v2::Decl,
    foreign_package: Option<&str>,
    owner: &str,
    field_name: &str,
    reference: &str,
    includes: &mut BTreeSet<String>,
) -> Result<(String, bool, Option<String>), GenerateError> {
    match &decl.kind {
        Some(v2::decl::Kind::TypeDef(td)) => Ok((
            fbs_scalar(td).to_string(),
            false,
            Some(constraint_comment(reference, td)),
        )),
        Some(v2::decl::Kind::StructDef(_)) => Ok((
            qualified_type_name(packages, decl, foreign_package, includes)?,
            false,
            None,
        )),
        Some(v2::decl::Kind::EnumDef(def)) => Ok((
            qualified_type_name(packages, decl, foreign_package, includes)?,
            projection::enum_field_needs_null_default(def),
            None,
        )),
        Some(v2::decl::Kind::EnumSetDef(esd)) => {
            let (scalar, comment) = enum_set_field_type(esd);
            Ok((scalar, false, comment))
        }
        Some(v2::decl::Kind::UnionDef(_)) => Ok((
            qualified_type_name(packages, decl, foreign_package, includes)?,
            false,
            None,
        )),
        _ => Err(GenerateError {
            message: format!(
                "{owner}.{field_name} references `{reference}`, a declaration kind this \
                 tier does not project yet — only a named scalar, struct, enum, enum set or \
                 union may be referenced from a field position here."
            ),
        }),
    }
}

/// The FlatBuffers name of a resolved struct, enum or union reference: for a
/// same-package reference [`Packages::reference`]; `pkg.Name` for a foreign
/// one, with `includes` gaining that package's
/// `include "pkg.fbs";` line (mirrors `ridl-backend-proto`'s
/// `qualified_message_name`). This only ever names the declaration — a
/// constraint comment and the `= null` default decision are each the calling
/// arm's own concern in [`named_field_type`].
fn qualified_type_name(
    packages: Packages,
    decl: &v2::Decl,
    foreign_package: Option<&str>,
    includes: &mut BTreeSet<String>,
) -> Result<String, GenerateError> {
    match foreign_package {
        Some(referenced_package) => {
            includes.insert(format!("{referenced_package}.fbs"));
            Ok(format!("{referenced_package}.{}", decl.name))
        }
        None => packages.reference(decl),
    }
}

/// The FlatBuffers scalar and use-site comment for an enum set (mirrors
/// `ridl-backend-proto`'s `enum_set_field_type`). A FlatBuffers enum field
/// holds one value, and an enum set is a combination of bits, so it gains no
/// declaration of its own — like a named scalar, it resolves at each use
/// site instead. The scalar is [`fbs_scalar`] at the enum set's declared
/// width; the bit names and positions become one comment line each, in the
/// form `LOW_FUEL = bit 0`. Emitting a FlatBuffers enum here instead would
/// imply a guarantee the target does not make (ADR-0013 decision 2): one
/// enum field holds one value, never a combination of bits.
fn enum_set_field_type(esd: &v2::EnumSetDef) -> (String, Option<String>) {
    let scalar = fbs_scalar(&v2::TypeDef {
        width: Some(v2::type_def::Width::IntWidth(esd.width)),
        ..Default::default()
    });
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

/// A table a container field or a union arm induces while walking the
/// package — a tuple's positional table, a map's entry table, or a union
/// arm's wrapper box — emitted after the declaration that reached it, since
/// none of the three exists as a declaration in source. Matches the
/// worklist pattern `ridl-backend-proto`'s `InducedTuple` uses; the kind
/// travels along because this backend generates entry and box tables too,
/// which proto3 never needs — it has a native `map<K, V>` and no union arm
/// this tier ever refuses.
#[derive(Debug, Clone)]
struct Induced {
    /// The generated table name: the [`resolve_field_type`] `hint` for a
    /// tuple, that hint plus `Entry` for a map, `<Union><Arm>Box` for a union
    /// arm ([`union_arm_type`]), or `<Name>Box` for a declaration rooted in a
    /// box ([`emit_structs`], ADR-0019 decision 8).
    name: String,
    kind: InducedKind,
    /// What the namespace claim names this table as, in the refusal a
    /// collision writes ([`Namespace`]). It is not part of [`InducedKind`],
    /// because two paths that reach one name with one shape still collapse to
    /// one emission whatever each of them was generated for.
    claim: &'static str,
}

/// The container that induced a generated table, carrying what is needed to
/// emit it — compared whole when two paths reach one name
/// ([`emit_induced_tables`]).
#[derive(Debug, Clone, PartialEq)]
enum InducedKind {
    Tuple(v2::TupleType),
    Entry(v2::MapType),
    /// A box table, holding the already-resolved `value` field — the same
    /// triple [`resolve_field_type`] and [`named_field_type`] return: the
    /// FlatBuffers type, whether it needs `= null`, and the constraint
    /// comment, if any. Two rules generate one: a union arm that is not
    /// itself a table (ADR-0019 decision 2, [`union_arm_type`]), and a
    /// declaration rooted in a box (decision 8, [`emit_structs`]).
    Box {
        type_text: String,
        needs_null_default: bool,
        comment: Option<String>,
    },
}

/// Emits every table the walk in [`emit_structs`] induced, named for the
/// path that reached it. The worklist is drained rather than iterated once:
/// emitting one induced table's fields can discover a container nested
/// inside it, which is appended to `induced` and picked up by a later pass
/// of this same loop.
///
/// Two different container types reaching one generated name is refused
/// rather than resolved by picking one: nothing upstream keeps two field
/// paths from mangling to the same CamelCase string, and there is no sound
/// way to choose between two different table shapes for one name. Identical
/// claims collapse to one emission. The generated name is also claimed in
/// the namespace scope, because nothing keeps a field path from mangling to
/// a name the package already declares — `ReadingBounds` induced at
/// `Reading.bounds` beside a declared `ReadingBounds` — and that is a
/// redefinition the target rejects ([`Namespace`]).
fn emit_induced_tables(
    out: &mut String,
    packages: Packages,
    induced: &mut Vec<Induced>,
    names: &mut Namespace,
    includes: &mut BTreeSet<String>,
) -> Result<(), GenerateError> {
    let mut seen: HashMap<String, InducedKind> = HashMap::new();
    let mut index = 0;
    while index < induced.len() {
        let item = induced[index].clone();
        index += 1;
        if let Some(previous) = seen.get(&item.name) {
            if *previous != item.kind {
                // A box is not a container and no field path reaches one, so
                // the container wording — and its "rename a field" remedy —
                // would misdirect an author whose declaration's `<Name>Box`
                // (ADR-0019 decision 8) met a union arm's `<Union><Arm>Box`
                // (decision 2). Two boxes of the *same* shape collapse above
                // rather than reaching here, which is why only a real
                // disagreement is refused.
                let remedy = if matches!(item.kind, InducedKind::Box { .. })
                    || matches!(previous, InducedKind::Box { .. })
                {
                    "a box table is named for the declaration or the union arm it wraps, and \
                     two of them spelled one name here — rename the declaration or the arm so \
                     they differ."
                } else {
                    "a container generates a table named for the field path that reaches it, \
                     and two different paths spelled one name here — rename a field so they \
                     differ."
                };
                return Err(GenerateError {
                    message: format!(
                        "the generated table name `{}` is claimed by two different generated \
                         tables; {remedy}",
                        item.name
                    ),
                });
            }
            continue;
        }
        seen.insert(item.name.clone(), item.kind.clone());
        names.claim(&item.name, item.claim)?;
        match &item.kind {
            InducedKind::Tuple(tuple) => {
                emit_tuple_table(out, packages, &item.name, tuple, induced, includes)?;
            }
            InducedKind::Entry(map) => {
                emit_entry_table(out, packages, &item.name, map, induced, includes)?;
            }
            InducedKind::Box {
                type_text,
                needs_null_default,
                comment,
            } => {
                emit_box_table(
                    out,
                    packages,
                    &item.name,
                    type_text,
                    *needs_null_default,
                    comment.clone(),
                )?;
            }
        }
    }
    Ok(())
}

/// One box table: a single `value` field, holding what [`union_arm_type`] or
/// [`push_root_box`] already resolved — the FlatBuffers type, the `= null`
/// default and the constraint comment an ordinary field carries at this same
/// position ([`push_field`]). Two rules generate one: a union arm that is not
/// itself a table (ADR-0019 decision 2) and a declaration rooted in a box
/// (decision 8).
///
/// The slot is read from the projection's own layout rather than written as a
/// number here, so the table this emits and the table
/// [`projection::max_size`] charges cannot be two different tables. One layout
/// serves both rules because decision 8 adopted decision 2's idiom:
/// `projection::root_box_table` delegates to `union_arm_box_table`, and a unit
/// test in `ridl-ir` pins the two equal, so reading the arm's layout here is
/// reading the root's as well. Nothing
/// here can itself induce a further table: the three kinds a box wraps — a
/// named scalar, an enum, an enum set — each resolve to a scalar or an enum
/// reference, never a container, so `induced` is not threaded through.
fn emit_box_table(
    out: &mut String,
    packages: Packages,
    name: &str,
    type_text: &str,
    needs_null_default: bool,
    comment: Option<String>,
) -> Result<(), GenerateError> {
    let layout = projection::union_arm_box_table();
    let [slot] = layout.slots.as_slice() else {
        return Err(GenerateError {
            message: format!(
                "the FlatBuffers projection describes a box table with {} slots, and a box \
                 holds exactly one value (ADR-0019 decisions 2 and 8).",
                layout.slots.len()
            ),
        });
    };
    out.push_str(&format!("\ntable {name} {{\n"));
    push_field(
        out,
        packages,
        name,
        "value",
        type_text,
        needs_null_default,
        comment,
        slot.id,
    )?;
    out.push_str("}\n");
    Ok(())
}

/// One induced tuple table: positional fields `field_1`, `field_2`, … with
/// ids from 0 (mirrors `ridl-backend-proto`'s `emit_induced_tuple`). A tuple
/// field is always named in typl source (typl §11), but positional access is
/// what a tuple actually offers, so the generated table uses the position
/// rather than carry the source name onto the wire.
fn emit_tuple_table(
    out: &mut String,
    packages: Packages,
    name: &str,
    tuple: &v2::TupleType,
    induced: &mut Vec<Induced>,
    includes: &mut BTreeSet<String>,
) -> Result<(), GenerateError> {
    let layout = projection::tuple_table(name, tuple)?;
    out.push_str(&format!("\ntable {name} {{\n"));
    for (slot, field) in layout.slots.iter().zip(tuple.fields.iter()) {
        let id = slot.id;
        // The 1-based position the generated field name carries is the slot's
        // own, taken from the layout rather than recomputed from the id.
        let projection::SlotSource::TupleField { position } = slot.source else {
            return Err(GenerateError {
                message: format!("{name} was given a slot that is not a tuple field."),
            });
        };
        let field_name = format!("field_{position}");
        let ty = field.r#type.as_ref().ok_or_else(|| GenerateError {
            message: format!("{name}.{field_name} carries no type in the IR."),
        })?;
        let hint = format!("{name}Field{position}");
        let (type_text, needs_null_default, comment) =
            resolve_field_type(packages, name, &field_name, &hint, ty, induced, includes)?;
        push_field(
            out,
            packages,
            name,
            &field_name,
            &type_text,
            needs_null_default,
            comment,
            id,
        )?;
    }
    out.push_str("}\n");
    Ok(())
}

/// One entry table for a map field: `key` at id 0, `value` at id 1, both
/// ordinary table fields — a value typed by an enum with no zero member, or
/// an optional scalar or enum value, takes `= null` here the same as anywhere
/// else ([`push_field`]).
///
/// FlatBuffers has no map type, so a map is a vector of these (typl §12.2).
/// The `(key)` attribute is deliberately NOT emitted: it obliges the
/// producer to write the vector sorted and nothing checks that at read
/// time, while typl §12.2 gives a map no ordering at all — and `planus`
/// cannot parse the attribute, which would put the map path outside the
/// validity oracle.
fn emit_entry_table(
    out: &mut String,
    packages: Packages,
    name: &str,
    map: &v2::MapType,
    induced: &mut Vec<Induced>,
    includes: &mut BTreeSet<String>,
) -> Result<(), GenerateError> {
    let key = map.key.as_ref().ok_or_else(|| GenerateError {
        message: format!("{name} is generated for a map that carries no key type in the IR."),
    })?;
    let value = map.value.as_ref().ok_or_else(|| GenerateError {
        message: format!("{name} is generated for a map that carries no value type in the IR."),
    })?;
    out.push_str(&format!("\ntable {name} {{\n"));
    let (key_text, key_needs_null, key_comment) = resolve_field_type(
        packages,
        name,
        "key",
        &format!("{name}Key"),
        key,
        induced,
        includes,
    )?;
    push_field(
        out,
        packages,
        name,
        "key",
        &key_text,
        key_needs_null,
        key_comment,
        projection::MAP_ENTRY_KEY_ID,
    )?;
    let (value_text, value_needs_null, value_comment) = resolve_field_type(
        packages,
        name,
        "value",
        &format!("{name}Value"),
        value,
        induced,
        includes,
    )?;
    push_field(
        out,
        packages,
        name,
        "value",
        &value_text,
        value_needs_null,
        value_comment,
        projection::MAP_ENTRY_VALUE_ID,
    )?;
    out.push_str("}\n");
    Ok(())
}

/// The FlatBuffers scalar for a direct primitive use at a field position. A
/// bare `integer` or `float` carries no derived width, so the full typl
/// domain is emitted: `long` and `double` (typl §4).
fn fbs_primitive(primitive: i32) -> &'static str {
    match v2::PrimitiveType::try_from(primitive) {
        Ok(v2::PrimitiveType::Boolean) => "bool",
        Ok(v2::PrimitiveType::Integer) => "long",
        Ok(v2::PrimitiveType::Float) => "double",
        Ok(v2::PrimitiveType::Bytes) => "[ubyte]",
        _ => "string",
    }
}

/// The FlatBuffers scalar for a resolved typl width (typl Appendix D).
/// Unlike proto3's varint encoding, FlatBuffers stores every scalar at its
/// declared byte width, so the full `uint8`..`uint64` palette is used rather
/// than widened to the nearest transport-native size — the narrow width is
/// real bytes saved on the wire, which is the reason to choose this target
/// (ADR-0013 decision 4).
fn fbs_scalar(td: &v2::TypeDef) -> &'static str {
    match &td.width {
        Some(v2::type_def::Width::IntWidth(width)) => match v2::IntWidth::try_from(*width) {
            Ok(v2::IntWidth::U8) => "ubyte",
            Ok(v2::IntWidth::U16) => "ushort",
            Ok(v2::IntWidth::U32) => "uint",
            Ok(v2::IntWidth::U64) => "ulong",
            Ok(v2::IntWidth::I8) => "byte",
            Ok(v2::IntWidth::I16) => "short",
            Ok(v2::IntWidth::I32) => "int",
            Ok(v2::IntWidth::I64) => "long",
            _ => "long",
        },
        Some(v2::type_def::Width::FloatWidth(width)) => match v2::FloatWidth::try_from(*width) {
            Ok(v2::FloatWidth::F32) => "float",
            _ => "double",
        },
        // No width table: boolean, string and bytes backings. A unit backing
        // implies the float primitive (typl §5.1), so its width is always
        // derived and never reaches this arm.
        None => match td
            .backing
            .as_ref()
            .and_then(|backing| backing.kind.as_ref())
        {
            Some(v2::backing::Kind::Primitive(primitive)) => {
                match v2::PrimitiveType::try_from(*primitive) {
                    Ok(v2::PrimitiveType::Boolean) => "bool",
                    Ok(v2::PrimitiveType::Bytes) => "[ubyte]",
                    _ => "string",
                }
            }
            _ => "string",
        },
    }
}

/// The constraint information FlatBuffers has no construct for, as a comment
/// on the line above the field it describes (design mirrors
/// `ridl-backend-proto`'s comment of the same purpose — the constraint text
/// itself does not depend on the target).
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
/// and kind-blind, matching ridl §11's single ordinal sequence.
///
/// Two rules here differ from the proto3 backend's identity table.
/// FlatBuffers scopes an enum's values inside the enum, not as siblings of
/// it, so no zero member needs synthesizing and no value is prefixed with
/// the enum's own name — two enums may each declare a member named `OK`
/// without conflict. And a retired ordinal (a `Reserved` tombstone)
/// contributes no member at all: a FlatBuffers enum declaration has no
/// `reserved` construct, and this table is a name-to-number map rather than
/// a wire layout, so a gap in the numbering is simply a gap.
///
/// The generated enum name is claimed in the namespace scope — a declared
/// type spelling `<Interface>Ordinal` collides with it — and each member is
/// claimed in the enum's own scope, because two interaction names colliding
/// under SCREAMING_SNAKE would emit a value redefinition the target rejects
/// ([`Namespace`]).
fn emit_identity_tables(
    out: &mut String,
    package: &v2::Package,
    names: &mut Namespace,
) -> Result<(), GenerateError> {
    for shape in package.shapes() {
        let enum_name = format!("{}Ordinal", type_name(shape.name));
        names.claim(
            &enum_name,
            &format!(
                "the identity table generated for interface `{}`",
                shape.name
            ),
        )?;
        let mut values = Namespace::values(&enum_name);
        out.push_str(&format!("\nenum {enum_name} : uint {{\n"));
        for decl in &shape.interface.interactions {
            // A nested member is no interaction: it has no wire identity. The
            // nested interface is written once, as its own interface, and its
            // instances share its ordinal space (ADR-0037).
            if matches!(
                decl.kind,
                Some(v2::decl::Kind::ReservedSlot(_) | v2::decl::Kind::NestedMember(_))
            ) {
                continue;
            }
            let member = screaming_snake_case(&decl.name);
            values.claim(
                &member,
                &format!("interaction `{}` of interface `{}`", decl.name, shape.name),
            )?;
            out.push_str(&format!("  {member} = {},\n", decl.ordinal));
        }
        out.push_str("}\n");
    }
    Ok(())
}

/// [`generate_with`] with no other packages — the single-package case. A
/// foreign reference fails rather than emitting an unresolvable name.
pub fn generate(package: &v2::Package) -> Result<Generated, GenerateError> {
    generate_with(package, &[])
}
