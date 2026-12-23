//! The proto3 name collisions of a lowered package: the names the `.proto`
//! of the package would define twice, and the C++ accessors `protoc` would
//! generate twice for one struct (ADR-0017, 2026-11-10 and 2026-12-23
//! amendments).
//!
//! The `.proto` emitter and the generated Rust proto3 codec both refuse a
//! package for which [`refusal`] returns one, so the rule and its text are
//! stated here only. The codec gives that message unless another refusal of
//! the Rust backend comes first, such as a collision between the generated
//! Rust names of the same pair.

use std::collections::{HashMap, HashSet};

use super::names::joined_camel;
use super::v1;
use crate::name::snake_case;
use v1::declaration::Kind;

/// The point of the `.proto` emitter's walk at which a name is claimed. The
/// emitter has refusals of its own, so it raises a [`Refusal`] when its walk
/// reaches [`Refusal::at`], and reports whichever refusal it meets first.
///
/// A declaration index is an index into `Model.declarations`, followed by the
/// induced tuples of the interactions, in the order of `Model.tuples`. A
/// member index is an index into the struct slots, the enum values or the
/// union arms.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Site {
    /// The name of a declaration.
    Declaration(usize),
    /// A member no source declares: the zero value synthesized for an enum,
    /// or the `oneof value` wrapper of a union. The wrapper is the first name
    /// of its message, so no refusal is at it.
    Synthesized(usize),
    /// A struct field, an enum value or a union arm.
    Member(usize, usize),
    /// A reserved name of an enum.
    Reserved(usize, usize),
    /// The C++ getter of a struct field.
    Getter(usize, usize),
    /// The C++ presence or size accessor of a struct field.
    Accessor(usize, usize),
    /// The root box message of a declaration.
    RootBox(usize),
    /// An entry of the worklist of tuples that struct fields and tuple fields
    /// reach, in discovery order.
    Tuple(usize),
    /// The ordinal table of an interface, by its index in `Model.interfaces`.
    Table(usize),
    /// The zero value of an ordinal table.
    TableZero(usize),
    /// An interaction in an ordinal table, by interface and slot index.
    Slot(usize, usize),
}

/// One name collision.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Refusal {
    pub at: Site,
    pub message: String,
}

/// The first name collision of the package `model` was lowered from, in the
/// order the `.proto` emitter writes the package: the declarations, the
/// induced tuples of the interactions, the root boxes, the other induced
/// tuples, then the ordinal tables. `None` when no name collides.
pub fn refusal(model: &v1::Model) -> Option<Refusal> {
    walk(model).err()
}

/// The name of the root box message of the declaration `name`.
///
/// The `.proto` emitter and [`refusal`] both spell root boxes, enum and ordinal
/// table members, ordinal tables and tuple messages with this function and the
/// ones below. Field and arm names are [`crate::name::snake_case`] on both
/// sides. The order of the walk is written in each of the two.
pub fn root_box_name(name: &str) -> String {
    format!("{name}Box")
}

/// A member name of the enum `enum_name`: both names in SCREAMING_SNAKE, the
/// enum's first. The values, the reserved names and the synthesized
/// `UNSPECIFIED` of an enum and of an ordinal table are spelled with it.
pub fn prefixed_name(enum_name: &str, member: &str) -> String {
    format!(
        "{}_{}",
        snake_case(enum_name).to_uppercase(),
        snake_case(member).to_uppercase()
    )
}

/// The name of the ordinal table of the interface shape `shape`: a declared
/// interface name, or the dotted name of a service with an inline body.
pub fn table_name(shape: &str) -> String {
    format!("{}Ordinal", joined_camel(shape))
}

/// The message name of a tuple written at the field `field` of `owner`.
pub fn field_tuple_name(owner: &str, field: &str) -> String {
    format!("{owner}{}", joined_camel(field))
}

/// The message name of a tuple written as an array element where the name
/// would otherwise be `hint`.
pub fn element_tuple_name(hint: &str) -> String {
    format!("{hint}Element")
}

/// The message name of a tuple written as a map value where the name would
/// otherwise be `hint`.
pub fn value_tuple_name(hint: &str) -> String {
    format!("{hint}Value")
}

/// The message name of a tuple written at the field at `index`, counted from
/// 0, of the tuple message `message`. The name counts from 1, as the field
/// numbers do.
pub fn nested_tuple_name(message: &str, index: usize) -> String {
    format!("{message}Field{}", index + 1)
}

/// One proto3 name scope. proto3 gives the schema two: the package — the
/// message and enum names, plus every enum's value names, which are siblings
/// of their enum — and one message's body, where field and `oneof` names
/// share one table.
struct Scope {
    /// Named in the refusal: ``package `veh.common` `` or ``message `Payload` ``.
    scope: String,
    /// Each projected name, to the description of the construct that claimed
    /// it.
    claimed: HashMap<String, String>,
}

impl Scope {
    fn new(scope: String) -> Self {
        Self {
            scope,
            claimed: HashMap::new(),
        }
    }

    fn claim(&mut self, at: Site, name: &str, source: &str) -> Result<(), Refusal> {
        match self.claimed.insert(name.to_string(), source.to_string()) {
            None => Ok(()),
            Some(previous) => Err(Refusal {
                at,
                message: format!(
                    "`{name}` is claimed twice in {}: once by {previous}, and again by \
                     {source}. proto3 rejects a name defined twice, so rename one of the \
                     two so their projected names differ.",
                    self.scope
                ),
            }),
        }
    }
}

/// A tuple a field reaches: the message name it takes, and its index in
/// `Model.tuples`.
type Reached = Vec<(String, usize)>;

fn walk(model: &v1::Model) -> Result<(), Refusal> {
    let package = model.name.as_ref().map_or("", |name| name.dotted.as_str());
    let mut names = Scope::new(format!("package `{package}`"));
    let mut tuples = Reached::new();

    for (index, declaration) in model.declarations.iter().enumerate() {
        let name = declared(declaration.name.as_ref());
        match declaration.kind.as_ref() {
            Some(Kind::Struct(def)) => {
                names.claim(Site::Declaration(index), name, &format!("struct `{name}`"))?;
                walk_struct(model, index, name, def, &mut tuples)?;
            }
            Some(Kind::Enum(def)) => walk_enum(&mut names, index, name, def)?,
            Some(Kind::Union(def)) => walk_union(&mut names, index, name, def)?,
            _ => {}
        }
    }

    let interaction_tuples = model.tuples.iter().filter(|tuple| {
        matches!(
            tuple.origin,
            Some(v1::induced_tuple::Origin::Interaction(_))
        )
    });
    for (offset, tuple) in interaction_tuples.enumerate() {
        names.claim(
            Site::Declaration(model.declarations.len() + offset),
            tuple.name.as_ref().map_or("", |name| name.wire.as_str()),
            "an interaction tuple named by lowering",
        )?;
    }

    for (index, declaration) in model.declarations.iter().enumerate() {
        if !matches!(
            declaration.kind,
            Some(Kind::Scalar(_) | Kind::Enum(_) | Kind::EnumSet(_))
        ) {
            continue;
        }
        let name = declared(declaration.name.as_ref());
        let box_name = root_box_name(name);
        names.claim(
            Site::RootBox(index),
            &box_name,
            &format!("the `{box_name}` message generated as the proto3 root of `{name}`"),
        )?;
    }

    walk_tuples(model, &mut names, tuples)?;
    walk_tables(model, &mut names)
}

fn declared(name: Option<&v1::Spellings>) -> &str {
    name.map_or("", |name| name.declared.as_str())
}

fn snake(name: Option<&v1::Spellings>) -> &str {
    name.map_or("", |name| name.snake.as_str())
}

/// The field names of one struct, then the C++ accessors `protoc` derives
/// from them. Union arms and the implicit presence of singular message-typed
/// fields are outside the accessor check (ADR-0017 decision 4,
/// driftsys/ridl#1215).
fn walk_struct(
    model: &v1::Model,
    index: usize,
    name: &str,
    def: &v1::Struct,
    tuples: &mut Reached,
) -> Result<(), Refusal> {
    let mut members = Scope::new(format!("message `{name}`"));
    let mut fields = Vec::new();
    for (slot, member) in def.slots.iter().enumerate() {
        let Some(v1::slot::Occupant::Field(field)) = member.occupant.as_ref() else {
            continue;
        };
        let source = format!(
            "field `{}` of struct `{name}`",
            declared(field.name.as_ref())
        );
        let projected = snake(field.name.as_ref());
        members.claim(Site::Member(index, slot), projected, &source)?;
        if let Some(ty) = field.r#type.as_ref() {
            let hint = field_tuple_name(name, declared(field.name.as_ref()));
            reach(model, &hint, ty, tuples);
        }
        fields.push((
            slot,
            cpp_field_name(projected),
            source,
            field.r#type.as_ref(),
        ));
    }

    // C++ spellings are compared apart from the proto names. Every getter is
    // registered before the derived accessors, to catch either field order.
    let mut accessors: HashMap<String, &str> = HashMap::new();
    for (slot, getter, source, _) in &fields {
        if let Some(previous) = accessors.insert(getter.clone(), source) {
            return Err(Refusal {
                at: Site::Getter(index, *slot),
                message: format!(
                    "protoc's C++ accessor `{getter}()` for {source} collides with \
                     the getter for {previous} in {}. Rename one of the fields \
                     so their C++ accessors differ.",
                    members.scope
                ),
            });
        }
    }
    for (slot, getter, source, ty) in &fields {
        let Some(ty) = ty else {
            continue;
        };
        let accessor = if ty.optional {
            format!("has_{getter}")
        } else if matches!(
            ty.kind,
            Some(v1::r#type::Kind::Array(_) | v1::r#type::Kind::Map(_))
        ) {
            format!("{getter}_size")
        } else {
            continue;
        };
        if let Some(previous) = accessors.insert(accessor.clone(), source) {
            return Err(Refusal {
                at: Site::Accessor(index, *slot),
                message: format!(
                    "protoc's C++ accessor `{accessor}()` for {source} collides with \
                     the accessor for {previous} in {}. Rename one of the fields \
                     so their C++ accessors differ.",
                    members.scope
                ),
            });
        }
    }
    Ok(())
}

/// An enum's name and its value names. Every value is prefixed with the
/// SCREAMING_SNAKE of the enum's name, and an enum with no zero value gets
/// `<PREFIX>_UNSPECIFIED`.
fn walk_enum(names: &mut Scope, index: usize, name: &str, def: &v1::Enum) -> Result<(), Refusal> {
    names.claim(Site::Declaration(index), name, &format!("enum `{name}`"))?;
    // The values of this enum alone: a reserved name conflicts only with them.
    let mut value_names: HashSet<String> = HashSet::new();
    if !def.values.iter().any(|value| value.value == 0) {
        let unspecified = prefixed_name(name, "UNSPECIFIED");
        names.claim(
            Site::Synthesized(index),
            &unspecified,
            &format!(
                "the `{unspecified} = 0` member synthesized for enum `{name}` (proto3 \
                 requires a zero-valued first member)"
            ),
        )?;
        value_names.insert(unspecified);
    }
    // A declared zero is written first.
    let zeros = def.values.iter().enumerate().filter(|(_, v)| v.value == 0);
    let others = def.values.iter().enumerate().filter(|(_, v)| v.value != 0);
    for (member, value) in zeros.chain(others) {
        let projected = prefixed_name(name, declared(value.name.as_ref()));
        names.claim(
            Site::Member(index, member),
            &projected,
            &format!("value `{}` of enum `{name}`", declared(value.name.as_ref())),
        )?;
        value_names.insert(projected);
    }
    for (slot, reserved) in def.retired.iter().enumerate() {
        let (None, Some(retired)) = (reserved.value, reserved.name.as_ref()) else {
            continue;
        };
        let projected = prefixed_name(name, &retired.declared);
        if value_names.contains(&projected) {
            return Err(Refusal {
                at: Site::Reserved(index, slot),
                message: format!(
                    "`{projected}` is both a live value and a reserved name of enum \
                     `{name}`: a declared value and the tombstone `reserved \
                     {}` project to one proto3 name. Rename one of the \
                     two so their projected names differ.",
                    retired.declared
                ),
            });
        }
    }
    Ok(())
}

/// A union's name, then the names in its message body: the `oneof value`
/// wrapper and the arms.
fn walk_union(names: &mut Scope, index: usize, name: &str, def: &v1::Union) -> Result<(), Refusal> {
    names.claim(Site::Declaration(index), name, &format!("union `{name}`"))?;
    if def.arms.is_empty() {
        return Ok(());
    }
    let mut members = Scope::new(format!("message `{name}`"));
    members.claim(
        Site::Synthesized(index),
        "value",
        "the `oneof value` wrapper every union message carries",
    )?;
    for (member, arm) in def.arms.iter().enumerate() {
        members.claim(
            Site::Member(index, member),
            snake(arm.name.as_ref()),
            &format!("arm `{}` of union `{name}`", declared(arm.name.as_ref())),
        )?;
    }
    Ok(())
}

/// The tuples a type position reaches, with the message name each takes
/// there: `hint`, extended with `Element` or `Value` in a collection.
fn reach(model: &v1::Model, hint: &str, ty: &v1::Type, tuples: &mut Reached) {
    match ty.kind.as_ref() {
        Some(v1::r#type::Kind::Tuple(reference)) => {
            let index = reference.index as usize;
            if index < model.tuples.len() {
                tuples.push((hint.to_string(), index));
            }
        }
        Some(v1::r#type::Kind::Array(array)) => {
            if let Some(element) = array.element.as_deref() {
                reach(model, &element_tuple_name(hint), element, tuples);
            }
        }
        Some(v1::r#type::Kind::Map(map)) => {
            if let Some(value) = map.value.as_deref() {
                reach(model, &value_tuple_name(hint), value, tuples);
            }
        }
        _ => {}
    }
}

/// The messages of the tuples that struct fields reach. Two paths that spell
/// one name share one message when the tuples have one shape.
fn walk_tuples(model: &v1::Model, names: &mut Scope, mut tuples: Reached) -> Result<(), Refusal> {
    let mut seen: HashMap<String, usize> = HashMap::new();
    let mut at = 0;
    while at < tuples.len() {
        let (name, index) = tuples[at].clone();
        let site = Site::Tuple(at);
        at += 1;
        if let Some(&previous) = seen.get(&name) {
            if !same_tuple(model, previous, index) {
                return Err(Refusal {
                    at: site,
                    message: format!(
                        "the generated message name {name} is claimed by two different tuple \
                         types; a tuple generates a message named for the path that reaches \
                         it, and two different paths spelled one name here — rename a field \
                         so they differ."
                    ),
                });
            }
            continue;
        }
        seen.insert(name.clone(), index);
        names.claim(
            site,
            &name,
            "a message generated for a tuple, named for the field path that reaches it",
        )?;
        for (position, field) in model.tuples[index].fields.iter().enumerate() {
            if let Some(ty) = field.r#type.as_ref() {
                let hint = nested_tuple_name(&name, position);
                reach(model, &hint, ty, &mut tuples);
            }
        }
    }
    Ok(())
}

/// Whether two entries of `Model.tuples` were written as one tuple type:
/// the same field names and types. What the lowering derives from the
/// position of a tuple is not compared.
fn same_tuple(model: &v1::Model, first: usize, second: usize) -> bool {
    let (Some(first), Some(second)) = (model.tuples.get(first), model.tuples.get(second)) else {
        return false;
    };
    first.fields.len() == second.fields.len()
        && first.fields.iter().zip(&second.fields).all(|(a, b)| {
            declared(a.name.as_ref()) == declared(b.name.as_ref())
                && same_type(model, a.r#type.as_ref(), b.r#type.as_ref())
        })
}

fn same_type(model: &v1::Model, first: Option<&v1::Type>, second: Option<&v1::Type>) -> bool {
    use v1::r#type::Kind as T;
    let (Some(first), Some(second)) = (first, second) else {
        return first.is_none() && second.is_none();
    };
    first.optional == second.optional
        && match (first.kind.as_ref(), second.kind.as_ref()) {
            (Some(T::Tuple(a)), Some(T::Tuple(b))) => {
                same_tuple(model, a.index as usize, b.index as usize)
            }
            (Some(T::Array(a)), Some(T::Array(b))) => {
                (a.min, a.max) == (b.min, b.max)
                    && same_type(model, a.element.as_deref(), b.element.as_deref())
            }
            (Some(T::Map(a)), Some(T::Map(b))) => {
                (a.min, a.max) == (b.min, b.max)
                    && same_type(model, a.key.as_deref(), b.key.as_deref())
                    && same_type(model, a.value.as_deref(), b.value.as_deref())
            }
            (a, b) => a == b,
        }
}

/// One `<Interface>Ordinal` enum per interface shape, with its
/// `<PREFIX>_UNSPECIFIED` member and one member per interaction. A nested
/// member and a retired slot take no name.
fn walk_tables(model: &v1::Model, names: &mut Scope) -> Result<(), Refusal> {
    for (index, interface) in model.interfaces.iter().enumerate() {
        let shape = match interface.identity.as_ref() {
            Some(v1::interface::Identity::Declared(name)) => name.declared.as_str(),
            Some(v1::interface::Identity::Service(name)) => name.dotted.as_str(),
            None => "",
        };
        let enum_name = table_name(shape);
        names.claim(
            Site::Table(index),
            &enum_name,
            &format!("the ordinal table generated for `{shape}` (ADR-0013 decision 3)"),
        )?;
        let unspecified = prefixed_name(&enum_name, "UNSPECIFIED");
        names.claim(
            Site::TableZero(index),
            &unspecified,
            &format!(
                "the `{unspecified} = 0` member synthesized for `{enum_name}` (ridl \
                 ordinals are 1-based)"
            ),
        )?;
        for (slot, member) in interface.slots.iter().enumerate() {
            let Some(v1::interaction_slot::Occupant::Interaction(interaction)) =
                member.occupant.as_ref()
            else {
                continue;
            };
            names.claim(
                Site::Slot(index, slot),
                &prefixed_name(&enum_name, declared(interaction.name.as_ref())),
                &format!(
                    "interaction `{}` of `{shape}`",
                    declared(interaction.name.as_ref())
                ),
            )?;
        }
    }
    Ok(())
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
