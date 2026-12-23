//! The proto3 name collisions of a lowered package: the names the `.proto`
//! of the package would define twice, the default JSON names two fields of
//! one message would share, the values of one enum that `protoc` reads as one
//! name, the names a message refers to that `protoc` would
//! resolve to the entry message of one of its own map fields, and the C++
//! accessors `protoc` would generate twice for one struct (ADR-0017,
//! 2026-11-10 and 2026-12-23 amendments).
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
    /// Each default JSON name of a field of a message, to the description of
    /// the field.
    json: HashMap<String, String>,
}

impl Scope {
    fn new(scope: String) -> Self {
        Self {
            scope,
            claimed: HashMap::new(),
            json: HashMap::new(),
        }
    }

    /// Claims the name of a field or a `oneof` arm, and its default JSON
    /// name, which `protoc` requires to be unique among the fields and arms
    /// of one message.
    fn claim_field(&mut self, at: Site, name: &str, source: &str) -> Result<(), Refusal> {
        self.claim(at, name, source)?;
        self.claim_json(at, name, source)
    }

    /// Claims the default JSON name of the field or arm `name`.
    fn claim_json(&mut self, at: Site, name: &str, source: &str) -> Result<(), Refusal> {
        let json = json_name(name);
        match self.json.insert(json.clone(), source.to_string()) {
            None => Ok(()),
            Some(previous) => Err(Refusal {
                at,
                message: format!(
                    "`{json}` is the default JSON name of two fields of {}: {previous}, and \
                     {source}. protoc rejects that, so rename one of the two so their \
                     JSON names differ.",
                    self.scope
                ),
            }),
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

/// The values of one enum, or of one ordinal table, by the key `protoc`
/// compares them with ([`enum_value_key`]). Two values of one enum with equal
/// keys are refused by `protoc`.
struct ValueKeys<'a> {
    enum_name: &'a str,
    /// Each key, to the value name that claimed it and the description of the
    /// value.
    claimed: HashMap<String, (String, String)>,
}

impl<'a> ValueKeys<'a> {
    fn new(enum_name: &'a str) -> Self {
        Self {
            enum_name,
            claimed: HashMap::new(),
        }
    }

    fn claim(&mut self, at: Site, value_name: &str, source: &str) -> Result<(), Refusal> {
        let key = enum_value_key(self.enum_name, value_name);
        match self
            .claimed
            .insert(key, (value_name.to_string(), source.to_string()))
        {
            None => Ok(()),
            Some((previous_name, previous)) => Err(Refusal {
                at,
                message: format!(
                    "`{previous_name}` and `{value_name}` are one value name to protoc in \
                     enum `{}`: {previous}, and {source}. protoc ignores case, underscores \
                     and the enum name at the front when it compares them, so rename one so \
                     their names differ.",
                    self.enum_name
                ),
            }),
        }
    }
}

/// The key `protoc` compares two values of one enum by: `value_name` with the
/// enum's name removed from the front, ignoring case and underscores, and the
/// rest in PascalCase. The name is kept whole when it does not start with the
/// enum's name, or when nothing follows it. In the PascalCase, an underscore is
/// removed and makes the next character upper case, which a digit uses up.
///
/// `protoc` accepts two values with equal keys when they have one number. The
/// language refuses two values with one number (TYPL-203).
fn enum_value_key(enum_name: &str, value_name: &str) -> String {
    let mut rest = value_name.char_indices();
    let prefixed = enum_name.chars().filter(|&c| c != '_').all(|wanted| {
        rest.find(|&(_, c)| c != '_')
            .is_some_and(|(_, c)| c.eq_ignore_ascii_case(&wanted))
    });
    let stripped = rest.as_str().trim_start_matches('_');
    let name = if prefixed && !stripped.is_empty() {
        stripped
    } else {
        value_name
    };
    let mut key = String::with_capacity(name.len());
    let mut upper = true;
    for c in name.chars() {
        if c == '_' {
            upper = true;
        } else {
            key.push(if upper {
                c.to_ascii_uppercase()
            } else {
                c.to_ascii_lowercase()
            });
            upper = false;
        }
    }
    key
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

    let interaction_tuples = model.tuples.iter().enumerate().filter(|(_, tuple)| {
        matches!(
            tuple.origin,
            Some(v1::induced_tuple::Origin::Interaction(_))
        )
    });
    for (offset, (index, tuple)) in interaction_tuples.enumerate() {
        let site = Site::Declaration(model.declarations.len() + offset);
        let name = tuple.name.as_ref().map_or("", |name| name.wire.as_str());
        names.claim(site, name, "an interaction tuple named by lowering")?;
        // A tuple nested in an interaction tuple is one of these too.
        tuple_map_entries(model, site, name, index)?;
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

/// The field names of one struct, then the C++ accessors `protoc` derives from
/// them, then their JSON names and the map entry messages of the map fields.
/// Union arms and the implicit presence of singular message-typed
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
    // The proto name and the tuple name hint of each field of `fields`.
    let mut hints = Vec::new();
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
        let hint = field_tuple_name(name, declared(field.name.as_ref()));
        if let Some(ty) = field.r#type.as_ref() {
            reach(model, &hint, ty, tuples);
        }
        hints.push((projected.to_string(), hint));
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

    // After the accessors, so that a pair both rules refuse, such as `class`
    // and `class_`, is reported for its accessors.
    let written: Vec<Written> = fields
        .iter()
        .zip(&hints)
        .map(|((slot, _, source, ty), (proto_name, hint))| Written {
            at: Site::Member(index, *slot),
            proto_name: proto_name.clone(),
            source: source.clone(),
            hint: hint.clone(),
            ty: *ty,
        })
        .collect();
    for field in &written {
        members.claim_json(field.at, &field.proto_name, &field.source)?;
    }
    map_entries(model, name, &written)
}

/// An enum's name and its value names. Every value is prefixed with the
/// SCREAMING_SNAKE of the enum's name, and an enum with no zero value gets
/// `<PREFIX>_UNSPECIFIED`.
fn walk_enum(names: &mut Scope, index: usize, name: &str, def: &v1::Enum) -> Result<(), Refusal> {
    names.claim(Site::Declaration(index), name, &format!("enum `{name}`"))?;
    // The values of this enum alone: a reserved name conflicts only with them.
    let mut value_names: HashSet<String> = HashSet::new();
    let mut keys = ValueKeys::new(name);
    if !def.values.iter().any(|value| value.value == 0) {
        let unspecified = prefixed_name(name, "UNSPECIFIED");
        let source = format!(
            "the `{unspecified} = 0` member synthesized for enum `{name}` (proto3 \
             requires a zero-valued first member)"
        );
        names.claim(Site::Synthesized(index), &unspecified, &source)?;
        keys.claim(Site::Synthesized(index), &unspecified, &source)?;
        value_names.insert(unspecified);
    }
    // A declared zero is written first.
    let zeros = def.values.iter().enumerate().filter(|(_, v)| v.value == 0);
    let others = def.values.iter().enumerate().filter(|(_, v)| v.value != 0);
    for (member, value) in zeros.chain(others) {
        let projected = prefixed_name(name, declared(value.name.as_ref()));
        let source = format!("value `{}` of enum `{name}`", declared(value.name.as_ref()));
        names.claim(Site::Member(index, member), &projected, &source)?;
        keys.claim(Site::Member(index, member), &projected, &source)?;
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
/// wrapper, the arms and the JSON names of the arms.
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
        members.claim_field(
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

/// One field of a message, as [`map_entries`] reads it.
struct Written<'a> {
    at: Site,
    proto_name: String,
    /// Named in the refusal.
    source: String,
    /// The message name a tuple written at this field takes.
    hint: String,
    ty: Option<&'a v1::Type>,
}

/// Refuses a message that refers by name to the entry message `protoc`
/// synthesizes for one of its map fields: `protoc` nests that message, named
/// `<Field>Entry`, inside the message, so the name resolves to it and not to
/// the type of the package. Only the message that declares the map is
/// affected, and a named scalar is not a reference, because it is written as
/// its backing type.
fn map_entries(model: &v1::Model, message: &str, fields: &[Written]) -> Result<(), Refusal> {
    // Each name the message refers to, to the first field that names it.
    let mut references: HashMap<String, &str> = HashMap::new();
    for field in fields {
        if let Some(ty) = field.ty {
            referred(model, &field.hint, ty, &mut |name| {
                references.entry(name.to_string()).or_insert(&field.source);
            });
        }
    }
    for field in fields {
        let Some(v1::r#type::Kind::Map(_)) = field.ty.and_then(|ty| ty.kind.as_ref()) else {
            continue;
        };
        let entry = format!("{}Entry", crate::name::camel_case(&field.proto_name));
        if let Some(source) = references.get(&entry) {
            return Err(Refusal {
                at: field.at,
                message: format!(
                    "`{entry}` is claimed twice in message `{message}`: once by the entry \
                     message protoc synthesizes for the map {}, and again by the type that \
                     {source} names. protoc resolves the name to the entry message, so \
                     rename the type or the map field so their names differ.",
                    field.source
                ),
            });
        }
    }
    Ok(())
}

/// Passes to `visit` each message or enum name that the `.proto` writes at a
/// type position whose tuple name hint is `hint`. A foreign type is written
/// qualified by its package, so its name is never that of an entry message.
fn referred(model: &v1::Model, hint: &str, ty: &v1::Type, visit: &mut impl FnMut(&str)) {
    match ty.kind.as_ref() {
        Some(v1::r#type::Kind::Named(reference)) => {
            if matches!(
                reference.kind(),
                v1::DeclKind::Struct | v1::DeclKind::Enum | v1::DeclKind::Union
            ) {
                visit(&reference.reference);
            }
        }
        Some(v1::r#type::Kind::Tuple(tuple)) => {
            if (tuple.index as usize) < model.tuples.len() {
                visit(hint);
            }
        }
        Some(v1::r#type::Kind::Array(array)) => {
            if let Some(element) = array.element.as_deref() {
                referred(model, &element_tuple_name(hint), element, visit);
            }
        }
        Some(v1::r#type::Kind::Map(map)) => {
            if let Some(value) = map.value.as_deref() {
                referred(model, &value_tuple_name(hint), value, visit);
            }
        }
        _ => {}
    }
}

/// [`map_entries`] of the message of the tuple `index`, which is written as
/// `message` with the fields `field_1`, `field_2` and so on. Those names
/// cannot share a default JSON name.
fn tuple_map_entries(
    model: &v1::Model,
    at: Site,
    message: &str,
    index: usize,
) -> Result<(), Refusal> {
    let Some(tuple) = model.tuples.get(index) else {
        return Ok(());
    };
    let fields: Vec<Written> = tuple
        .fields
        .iter()
        .enumerate()
        .map(|(position, field)| Written {
            at,
            proto_name: format!("field_{}", position + 1),
            source: format!("field `{}` of the tuple", declared(field.name.as_ref())),
            hint: nested_tuple_name(message, position),
            ty: field.r#type.as_ref(),
        })
        .collect();
    map_entries(model, message, &fields)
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
        tuple_map_entries(model, site, &name, index)?;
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
        let mut keys = ValueKeys::new(&enum_name);
        let unspecified = prefixed_name(&enum_name, "UNSPECIFIED");
        let source = format!(
            "the `{unspecified} = 0` member synthesized for `{enum_name}` (ridl \
             ordinals are 1-based)"
        );
        names.claim(Site::TableZero(index), &unspecified, &source)?;
        keys.claim(Site::TableZero(index), &unspecified, &source)?;
        for (slot, member) in interface.slots.iter().enumerate() {
            let Some(v1::interaction_slot::Occupant::Interaction(interaction)) =
                member.occupant.as_ref()
            else {
                continue;
            };
            let projected = prefixed_name(&enum_name, declared(interaction.name.as_ref()));
            let source = format!(
                "interaction `{}` of `{shape}`",
                declared(interaction.name.as_ref())
            );
            names.claim(Site::Slot(index, slot), &projected, &source)?;
            keys.claim(Site::Slot(index, slot), &projected, &source)?;
        }
    }
    Ok(())
}

/// The default JSON name `protoc` 29.3 gives the field `name` (`ToJsonName`
/// in `descriptor.cc`): the underscores are removed, and a character that
/// follows one is upper-cased.
fn json_name(name: &str) -> String {
    let mut json = String::with_capacity(name.len());
    let mut upper = false;
    for character in name.chars() {
        if character == '_' {
            upper = true;
        } else if upper {
            json.push(character.to_ascii_uppercase());
            upper = false;
        } else {
            json.push(character);
        }
    }
    json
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

#[cfg(test)]
mod tests {
    use super::enum_value_key;

    #[test]
    fn the_enum_value_key_follows_protoc() {
        for (enum_name, value_name, key) in [
            ("E", "E_UNSPECIFIED", "Unspecified"),
            ("IOrdinal", "I_ORDINAL_X_1", "X1"),
            // The enum name is not at the front, so the name is kept whole.
            ("Ab", "A_CD", "ACd"),
            // Nothing follows the enum name, so the name is kept whole.
            ("Ab", "A_B_", "AB"),
            // A digit uses up the upper case an underscore asks for.
            ("E", "E_X_1A", "X1a"),
            ("E", "E_X1_A", "X1A"),
        ] {
            assert_eq!(enum_value_key(enum_name, value_name), key, "{value_name}");
        }
    }
}
