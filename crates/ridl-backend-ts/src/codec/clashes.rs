//! The names that fail beside another declaration: the sources for which the
//! code `flatc --ts` writes for the `.fbs` of the package does not type-check,
//! or `flatc` refuses the `.fbs`.
//!
//! Each rule here is a rule of the TypeScript generator of `flatc` 25.12.19
//! (`idl_gen_ts.cpp`, and the clash checks of `idl_parser.cpp`). A change of
//! `.flatc-version` has to check them again.

use std::collections::{HashMap, HashSet};

use ridl_ir::codegen::proto3_names::table_name;
use ridl_ir::codegen::v1;

use super::{
    Codec, declared_name, declared_name_of_interface, escape, flatc_type, lower_camel, refuse,
    tuple_name,
};
use crate::GenerateError;

/// One table of the `.fbs`, with its fields in the order of their ids, which is
/// the order `flatc` writes them in.
struct Table<'a> {
    /// The name in the schema.
    name: &'a str,
    /// What the table is, for a message.
    label: String,
    fields: Vec<Field<'a>>,
}

/// One field of a table that `flatc` writes code for. The placeholder of a
/// retired ordinal is deprecated, so it has no code and is left out.
struct Field<'a> {
    /// The id of the field in the schema.
    id: u32,
    /// The name in the source: the declared name of a field or of a tuple
    /// element, or the name in the schema for a field that the schema
    /// generates.
    declared: String,
    /// The name of the field in the schema.
    schema: String,
    /// The member `flatc` writes: [`super::accessor`].
    member: String,
    wire: Wire<'a>,
}

/// What `flatc` writes for one field, as far as a name depends on it.
enum Wire<'a> {
    /// A number or a boolean. `bigint` says `flatc` reads the global `BigInt`
    /// for it: a 64-bit field with a default.
    Scalar {
        bigint: bool,
    },
    /// An enum. `default` is the name of the member that the constructor gives
    /// the field, when the field has a default.
    Enum {
        name: &'a str,
        default: Option<&'a str>,
    },
    Text,
    Bytes,
    /// A table or a union wrapper. `None` names one of another package.
    Table(Option<&'a str>),
    Vector(Element<'a>),
    Map,
}

/// The element of a vector.
enum Element<'a> {
    Scalar(v1::FbScalarType),
    Enum(&'a str),
    Text,
    Table(Option<&'a str>),
}

impl Wire<'_> {
    /// Whether `flatc` passes the field to a table as an offset.
    fn is_offset(&self) -> bool {
        !matches!(self, Wire::Scalar { .. } | Wire::Enum { .. })
    }

    /// Whether the field is a `.fbs` vector.
    fn is_vector(&self) -> bool {
        matches!(self, Wire::Bytes | Wire::Vector(_) | Wire::Map)
    }

    /// Whether `flatc` writes the typed array method `<field>Array`: for a
    /// vector of numbers, booleans or enums, but not of 64-bit integers.
    fn has_typed_array(&self) -> bool {
        match self {
            Wire::Bytes | Wire::Vector(Element::Enum(_)) => true,
            Wire::Vector(Element::Scalar(scalar)) => typed_array(*scalar).is_some(),
            _ => false,
        }
    }

    /// The JavaScript globals that the code of the table reads or names for
    /// the field, and that a declaration of the same name hides.
    fn globals(&self) -> Vec<&'static str> {
        match self {
            Wire::Text | Wire::Bytes | Wire::Vector(Element::Text) => vec!["Uint8Array"],
            Wire::Scalar { bigint: true } => vec!["BigInt"],
            Wire::Vector(Element::Enum(_)) => vec!["Int32Array"],
            Wire::Vector(Element::Scalar(scalar)) => match typed_array(*scalar) {
                // The vector builder of numbers has an overload that takes a
                // `Uint8Array`.
                Some(array) if *scalar != v1::FbScalarType::Bool => vec![array, "Uint8Array"],
                Some(array) => vec![array],
                None => vec!["BigInt"],
            },
            _ => Vec::new(),
        }
    }
}

/// The typed array of a vector of `scalar`, or `None` for a 64-bit integer.
fn typed_array(scalar: v1::FbScalarType) -> Option<&'static str> {
    use v1::FbScalarType as Scalar;
    match scalar {
        Scalar::Bool | Scalar::Byte => Some("Int8Array"),
        Scalar::Ubyte => Some("Uint8Array"),
        Scalar::Short => Some("Int16Array"),
        Scalar::Ushort => Some("Uint16Array"),
        Scalar::Int => Some("Int32Array"),
        Scalar::Uint => Some("Uint32Array"),
        Scalar::Float => Some("Float32Array"),
        Scalar::Double => Some("Float64Array"),
        Scalar::Long | Scalar::Ulong | Scalar::Unspecified => None,
    }
}

/// The member `flatc --ts` writes for the helper `suffix` of the vector field
/// `field` of the schema, `<field>Length` or `<field>Array`.
fn helper(field: &str, suffix: &str) -> String {
    escape(&lower_camel(&format!("{field}_{suffix}")))
}

/// The name, without `.ts`, of the file `flatc --ts` writes for the type
/// `name`: a `_` or a `-` comes before each upper case letter that follows a
/// lower case one, and before each character that follows a digit and is
/// neither a digit nor lower case, and before a digit that follows a lower
/// case letter. The `_` before a digit is then dropped, as is a `_` that
/// starts the name.
fn file_name(name: &str) -> String {
    let chars: Vec<char> = name.chars().collect();
    let mut snake = String::with_capacity(name.len());
    for (index, &c) in chars.iter().enumerate() {
        if index > 0 && c != '_' && !c.is_ascii_lowercase() {
            let previous = chars[index - 1];
            if previous.is_ascii_lowercase() || (previous.is_ascii_digit() && !c.is_ascii_digit()) {
                snake.push('_');
            }
        }
        snake.push(c.to_ascii_lowercase());
    }
    let mut out = String::with_capacity(snake.len());
    let mut chars = snake.chars().enumerate().peekable();
    while let Some((index, c)) = chars.next() {
        if c != '_' {
            out.push(c);
        } else if index > 0 && !chars.peek().is_some_and(|(_, next)| next.is_ascii_digit()) {
            out.push('-');
        }
    }
    out
}

/// The word for the kind of a declaration that `flatc` writes a type for, or
/// for the box of.
fn kind_word(declaration: &v1::Declaration) -> &'static str {
    match declaration.kind {
        Some(v1::declaration::Kind::Struct(_)) => "struct",
        Some(v1::declaration::Kind::Union(_)) => "union",
        Some(v1::declaration::Kind::Enum(_)) => "enum",
        Some(v1::declaration::Kind::EnumSet(_)) => "enumset",
        _ => "scalar",
    }
}

fn label(declaration: &v1::Declaration) -> String {
    format!(
        "{} `{}`",
        kind_word(declaration),
        declared_name(declaration)
    )
}

impl<'a> Codec<'a> {
    /// Refuses the sources whose names fail beside another declaration. The
    /// caller runs it when the module imports the barrel of `flatc`.
    pub(super) fn check_flatc_clashes(&self) -> Result<(), GenerateError> {
        let mut tables: Vec<Table<'a>> = Vec::new();
        for table in self.tables() {
            tables.push(self.clash_table(table, &tables));
        }
        for (table, projected) in tables.iter().zip(self.tables()) {
            if matches!(
                projected.source,
                Some(v1::fb_table::Source::StructDeclaration(_))
            ) {
                self.check_members(table)?;
            }
        }
        self.check_schema_names(&tables)?;
        for table in &tables {
            self.check_shadows(table)?;
        }
        self.check_type_names(&tables)?;
        self.check_globals(&tables)
    }

    fn refusal<T>(&self, what: &str, why: &str) -> Result<T, GenerateError> {
        refuse(format!(
            "the TypeScript codec refuses {what} of package `{}`: {why}",
            self.package
        ))
    }

    /// Two members of one class: two fields, a field and a method of a vector
    /// field, or a field and a parameter of `create<S>`.
    fn check_members(&self, table: &Table<'a>) -> Result<(), GenerateError> {
        let mut members: HashMap<&str, &Field<'a>> = HashMap::new();
        for field in &table.fields {
            if let Some(first) = members.insert(&field.member, field) {
                return self.refusal(
                    &format!(
                        "fields `{}` and `{}` of {}",
                        first.declared, field.declared, table.label
                    ),
                    &format!("`flatc --ts` writes the member `{}` for both", field.member),
                );
            }
        }
        for vector in table.fields.iter().filter(|field| field.wire.is_vector()) {
            let name = &vector.schema;
            let typed = vector
                .wire
                .has_typed_array()
                .then(|| (helper(name, "array"), "typed array"));
            for (method, kind) in [Some((helper(name, "length"), "length")), typed]
                .into_iter()
                .flatten()
            {
                if let Some(field) = members.get(method.as_str()) {
                    return self.refusal(
                        &format!("field `{}` of {}", field.declared, table.label),
                        &format!(
                            "its `flatc` member `{method}` is also the name of the {kind} method \
                             of vector field `{}`",
                            vector.declared
                        ),
                    );
                }
            }
        }
        if !has_create(table) {
            return Ok(());
        }
        for offset in table.fields.iter().filter(|field| field.wire.is_offset()) {
            let parameter = format!("{}Offset", offset.member);
            if let Some(field) = members
                .get(parameter.as_str())
                .filter(|field| !field.wire.is_offset())
            {
                return self.refusal(
                    &format!("field `{}` of {}", field.declared, table.label),
                    &format!(
                        "`flatc --ts` writes the parameter `{parameter}` of `create{}` for it and \
                         for field `{}`",
                        table.name, offset.declared
                    ),
                );
            }
        }
        Ok(())
    }

    /// `flatc` refuses a field that has the name of a table it has declared or
    /// referenced before it in the schema. The schema holds the declarations
    /// in order, then the tables they generate.
    fn check_schema_names(&self, tables: &[Table<'a>]) -> Result<(), GenerateError> {
        let declarations = &self.model.declarations;
        let composite = |name: &str| {
            declarations.iter().find(|declaration| {
                declared_name(declaration) == name
                    && matches!(
                        declaration.kind,
                        Some(v1::declaration::Kind::Struct(_) | v1::declaration::Kind::Union(_))
                    )
            })
        };
        let mut read: HashSet<&str> = HashSet::new();
        let check = |read: &HashSet<&str>, field: &str, declared: &str, owner: &str| match read
            .contains(field)
            .then(|| composite(field))
            .flatten()
        {
            Some(table) => self.refusal(
                &format!("field `{declared}` of {owner}"),
                &format!("`flatc` refuses a field with the name of {}", label(table)),
            ),
            None => Ok(()),
        };
        for declaration in declarations {
            let name = declared_name(declaration);
            match &declaration.kind {
                Some(v1::declaration::Kind::Struct(shape)) => {
                    read.insert(name);
                    for slot in &shape.slots {
                        match &slot.occupant {
                            Some(v1::slot::Occupant::Field(field)) => {
                                let declared =
                                    field.name.as_ref().map_or("", |n| n.declared.as_str());
                                check(
                                    &read,
                                    &ridl_ir::name::snake_case(declared),
                                    declared,
                                    &label(declaration),
                                )?;
                                read.extend(field.r#type.as_ref().and_then(referenced));
                            }
                            Some(v1::slot::Occupant::Retired(_)) => {
                                let placeholder = format!("reserved_{}", slot.ordinal);
                                check(&read, &placeholder, &placeholder, &label(declaration))?;
                            }
                            None => {}
                        }
                    }
                }
                Some(v1::declaration::Kind::Union(shape)) => {
                    read.extend(
                        shape
                            .arms
                            .iter()
                            .filter_map(|arm| arm.r#type.as_ref())
                            .map(|reference| reference.reference.as_str()),
                    );
                    read.insert(name);
                    check(&read, "value", "value", &label(declaration))?;
                }
                _ => {}
            }
        }
        read.extend(declarations.iter().map(declared_name));
        for (table, projected) in tables.iter().zip(self.tables()) {
            if matches!(
                projected.source,
                Some(
                    v1::fb_table::Source::StructDeclaration(_)
                        | v1::fb_table::Source::UnionWrapper(_)
                )
            ) {
                continue;
            }
            for field in &table.fields {
                if field.declared == field.schema {
                    check(&read, &field.schema, &field.declared, &table.label)?;
                } else if let Some(named) = read
                    .contains(field.schema.as_str())
                    .then(|| composite(&field.schema))
                    .flatten()
                {
                    return self.refusal(
                        &format!("field `{}` of {}", field.declared, table.label),
                        &format!(
                            "`flatc` names the field `{}`, and refuses a field with the name of {}",
                            field.schema,
                            label(named)
                        ),
                    );
                }
            }
        }
        Ok(())
    }

    /// A parameter or a local of the table that takes the name of an enum or
    /// of the class that the same code reads.
    fn check_shadows(&self, table: &Table<'a>) -> Result<(), GenerateError> {
        // The constructor gives an enum field its default, and takes every
        // field as a parameter.
        for (position, field) in table.fields.iter().enumerate() {
            let Wire::Enum {
                name,
                default: Some(member),
            } = field.wire
            else {
                continue;
            };
            let spelled = flatc_type(name);
            if let Some((hidden, parameter)) = table
                .fields
                .iter()
                .enumerate()
                .find(|(_, parameter)| parameter.member == spelled)
            {
                // An earlier parameter that is an array has a `length`, which
                // TypeScript accepts as a value of the enum.
                if member == "length" && hidden < position && parameter.wire.is_vector() {
                    continue;
                }
                return self.refusal(
                    &format!("field `{}` of {}", parameter.declared, table.label),
                    &format!(
                        "the parameter `{spelled}` that `flatc --ts` writes for it hides enum \
                         `{name}`"
                    ),
                );
            }
        }
        // `pack` declares a local for each offset, and `create<S>` takes a
        // parameter for each field. Both call methods of the class.
        let class = flatc_type(table.name);
        let create = has_create(table);
        for field in &table.fields {
            let local = field.wire.is_offset() && field.member == class;
            let parameter = if field.wire.is_offset() {
                format!("{}Offset", field.member)
            } else {
                field.member.clone()
            };
            if local || (create && parameter == class) {
                return self.refusal(
                    &format!("field `{}` of {}", field.declared, table.label),
                    &format!(
                        "the name `{class}` that `flatc --ts` writes for it hides the class of {}",
                        table.label
                    ),
                );
            }
        }
        Ok(())
    }

    /// Two types that the barrel exports under one name, or that `flatc`
    /// writes to one file.
    fn check_type_names(&self, tables: &[Table<'a>]) -> Result<(), GenerateError> {
        let mut types: Vec<(String, String)> = tables
            .iter()
            .map(|table| (table.name.to_string(), table.label.clone()))
            .collect();
        for declaration in &self.model.declarations {
            let name = declared_name(declaration);
            match declaration.kind {
                Some(v1::declaration::Kind::Enum(_)) => {
                    types.push((name.to_string(), label(declaration)));
                }
                Some(v1::declaration::Kind::Union(_)) => types.push((
                    format!("{name}Union"),
                    format!("the arm enum of union `{name}`"),
                )),
                _ => {}
            }
        }
        // The `.fbs` names the enum after the name of the interface shape,
        // which is the qualified name of the service for an inline body.
        for interface in &self.model.interfaces {
            let (kind, shape) = match &interface.identity {
                Some(v1::interface::Identity::Service(name)) => ("service", name.dotted.as_str()),
                _ => (
                    "interface",
                    declared_name_of_interface(self.model, interface),
                ),
            };
            types.push((
                table_name(shape),
                format!(
                    "the identity table of {kind} `{}`",
                    declared_name_of_interface(self.model, interface)
                ),
            ));
        }
        self.check_object_pair()?;
        let names: HashMap<&str, &str> = types
            .iter()
            .map(|(name, label)| (flatc_type(name), label.as_str()))
            .collect();
        for table in tables {
            // `flatc` leaves `Object_T` out of the barrel.
            if table.name == "Object" {
                continue;
            }
            let class = format!("{}T", flatc_type(table.name));
            if let Some(other) = names.get(class.as_str()) {
                return self.refusal(
                    other,
                    &format!(
                        "its name `{class}` is also the object class that `flatc --ts` writes for \
                         {}",
                        table.label
                    ),
                );
            }
        }
        let mut files: HashMap<String, &str> = HashMap::new();
        for (name, label) in &types {
            let file = file_name(name);
            if let Some(first) = files.get(&file) {
                return self.refusal(
                    &format!("{first} and {label}"),
                    &format!("`flatc --ts` writes both to the file `{file}.ts`"),
                );
            }
            files.insert(file, label);
        }
        Ok(())
    }

    /// `flatc` writes the type `Object` as `Object_`. The code generated for a
    /// pair of the two does not type-check when `Object` is an enum, when
    /// `Object_` is an enum and `Object` is public, or when `Object_` is a
    /// struct or a union and is public.
    fn check_object_pair(&self) -> Result<(), GenerateError> {
        let find = |name: &str| {
            self.model.declarations.iter().find(|declaration| {
                declared_name(declaration) == name
                    && matches!(
                        declaration.kind,
                        Some(
                            v1::declaration::Kind::Struct(_)
                                | v1::declaration::Kind::Union(_)
                                | v1::declaration::Kind::Enum(_)
                        )
                    )
            })
        };
        let (Some(object), Some(other)) = (find("Object"), find("Object_")) else {
            return Ok(());
        };
        let is_enum = |declaration: &v1::Declaration| {
            matches!(declaration.kind, Some(v1::declaration::Kind::Enum(_)))
        };
        let public =
            |declaration: &v1::Declaration| declaration.visibility() != v1::Visibility::Internal;
        let fails = is_enum(object) || public(if is_enum(other) { object } else { other });
        if !fails {
            return Ok(());
        }
        self.refusal(
            &format!("{} and {}", label(object), label(other)),
            "`flatc --ts` writes both as the type `Object_`",
        )
    }

    /// The file of a table declares its own name and imports the types of its
    /// fields, and each of them hides the global of the same name.
    fn check_globals(&self, tables: &[Table<'a>]) -> Result<(), GenerateError> {
        for table in tables {
            let mut scope: HashSet<&str> = HashSet::from([table.name]);
            for field in &table.fields {
                scope.extend(match field.wire {
                    Wire::Enum { name, .. } | Wire::Vector(Element::Enum(name)) => Some(name),
                    Wire::Table(name) | Wire::Vector(Element::Table(name)) => name,
                    _ => None,
                });
            }
            for field in &table.fields {
                for global in field.wire.globals() {
                    if !scope.contains(global) {
                        continue;
                    }
                    let Some(declaration) = self
                        .model
                        .declarations
                        .iter()
                        .find(|declaration| declared_name(declaration) == global)
                    else {
                        continue;
                    };
                    return self.refusal(
                        &label(declaration),
                        &format!(
                            "the code that `flatc --ts` writes for field `{}` of {} reads the \
                             global `{global}`, which this name hides",
                            field.declared, table.label
                        ),
                    );
                }
            }
        }
        Ok(())
    }

    /// `table` with the names and the wire kinds of its fields.
    fn clash_table(&self, table: &'a v1::FbTable, earlier: &[Table<'a>]) -> Table<'a> {
        use v1::fb_table::Source;
        let model = self.model;
        let declaration = |index: u32| model.declarations.get(index as usize);
        let of = |index: u32| declaration(index).map(label).unwrap_or_default();
        let label = match &table.source {
            Some(Source::StructDeclaration(index) | Source::UnionWrapper(index)) => of(*index),
            Some(Source::RootBox(index)) => format!("the box table of {}", of(*index)),
            Some(Source::ArmBox(arm)) => {
                let name = match declaration(arm.declaration).and_then(|d| d.kind.as_ref()) {
                    Some(v1::declaration::Kind::Union(shape)) => shape
                        .arms
                        .get(arm.arm as usize)
                        .and_then(|arm| arm.name.as_ref())
                        .map_or("", |name| name.declared.as_str()),
                    _ => "",
                };
                format!("the box table of arm `{name}` of {}", of(arm.declaration))
            }
            Some(Source::Tuple(index)) => match model
                .tuples
                .get(*index as usize)
                .and_then(|tuple| tuple.origin.as_ref())
            {
                Some(v1::induced_tuple::Origin::Declaration(path)) => format!(
                    "the table of the tuple at `{}.{}`",
                    declaration(path.declaration).map_or("", declared_name),
                    path.segments.join(".")
                ),
                Some(v1::induced_tuple::Origin::Interaction(path)) => format!(
                    "the table of the tuple of `{}`",
                    super::interaction_path(model, path)
                ),
                None => format!(
                    "the table of the tuple `{}`",
                    model.tuples.get(*index as usize).map_or("", tuple_name)
                ),
            },
            Some(Source::MapEntry(_)) => self.entry_label(table, earlier),
            None => format!("the table `{}`", table.name),
        };
        let mut slots: Vec<&v1::FbSlot> = table.slots.iter().collect();
        slots.sort_by_key(|slot| slot.id);
        let fields = slots
            .into_iter()
            .filter_map(|slot| self.clash_field(table, slot))
            .collect();
        Table {
            name: &table.name,
            label,
            fields,
        }
    }

    /// The entry table `table` of a map, named after the field that holds the
    /// map. A map is written only at a field of an earlier table, one of
    /// `earlier`.
    fn entry_label(&self, table: &v1::FbTable, earlier: &[Table<'a>]) -> String {
        let own = earlier.len();
        for (owner, projected) in earlier.iter().zip(self.tables()) {
            for slot in &projected.slots {
                let holds = matches!(
                    slot.wire.as_ref().and_then(|wire| wire.kind.as_ref()),
                    Some(v1::fb_wire::Kind::Map(map)) if map.entry_table as usize == own
                );
                if !holds {
                    continue;
                }
                let field = owner.fields.iter().find(|field| field.id == slot.id);
                return format!(
                    "the entry table of the map in field `{}` of {}",
                    field.map_or("", |field| field.declared.as_str()),
                    owner.label
                );
            }
        }
        format!("the entry table `{}`", table.name)
    }

    fn clash_field(&self, table: &v1::FbTable, slot: &'a v1::FbSlot) -> Option<Field<'a>> {
        use v1::fb_slot::Source;
        let model = self.model;
        let mut ty = None;
        let (declared, name) = match slot.source.as_ref()? {
            Source::Field(index) => {
                let Some(v1::fb_table::Source::StructDeclaration(owner)) = table.source else {
                    return None;
                };
                let Some(v1::declaration::Kind::Struct(shape)) =
                    model.declarations.get(owner as usize)?.kind.as_ref()
                else {
                    return None;
                };
                let v1::slot::Occupant::Field(field) =
                    shape.slots.get(*index as usize)?.occupant.as_ref()?
                else {
                    return None;
                };
                ty = field.r#type.as_ref();
                let declared = field.name.as_ref()?.declared.clone();
                let name = ridl_ir::name::snake_case(&declared);
                (declared, name)
            }
            Source::RetiredOrdinal(_) => return None,
            Source::TuplePosition(position) => {
                let name = format!("field_{position}");
                let element = match table.source {
                    Some(v1::fb_table::Source::Tuple(tuple)) => model
                        .tuples
                        .get(tuple as usize)
                        .and_then(|tuple| tuple.fields.get((*position as usize).checked_sub(1)?))
                        .and_then(|field| field.name.as_ref()),
                    _ => None,
                };
                let declared = element.map_or_else(|| name.clone(), |n| n.declared.clone());
                (declared, name)
            }
            Source::Key(_) => ("key".to_string(), "key".to_string()),
            Source::Value(_) | Source::Wrapped(_) => ("value".to_string(), "value".to_string()),
        };
        let member = escape(&lower_camel(&name));
        let wire = self.clash_wire(slot, ty);
        Some(Field {
            id: slot.id,
            declared,
            schema: name,
            member,
            wire,
        })
    }

    /// The wire kind of `slot`. The model gives none for a table of another
    /// package, or for a vector of one, which `ty` then tells apart.
    fn clash_wire(&self, slot: &'a v1::FbSlot, ty: Option<&v1::Type>) -> Wire<'a> {
        use v1::fb_wire::Kind;
        match slot.wire.as_ref().and_then(|wire| wire.kind.as_ref()) {
            Some(Kind::Scalar(scalar)) => Wire::Scalar {
                bigint: !slot.needs_null_default && typed_array(scalar.r#type()).is_none(),
            },
            Some(Kind::Enum(shape)) => {
                let (name, member) = self.clash_enum(shape);
                Wire::Enum {
                    name,
                    default: (!slot.needs_null_default).then_some(member),
                }
            }
            Some(Kind::Text(_)) => Wire::Text,
            Some(Kind::Bytes(_)) => Wire::Bytes,
            Some(Kind::Table(index) | Kind::UnionWrapper(index)) => {
                Wire::Table(self.wire_table(*index))
            }
            Some(Kind::Vector(vector)) => Wire::Vector(
                match vector
                    .element
                    .as_ref()
                    .and_then(|element| element.kind.as_ref())
                {
                    Some(Kind::Scalar(scalar)) => Element::Scalar(scalar.r#type()),
                    Some(Kind::Enum(shape)) => Element::Enum(self.clash_enum(shape).0),
                    Some(Kind::Text(_)) => Element::Text,
                    Some(Kind::Table(index) | Kind::UnionWrapper(index)) => {
                        Element::Table(self.wire_table(*index))
                    }
                    _ => Element::Table(None),
                },
            ),
            Some(Kind::Map(_)) => Wire::Map,
            None => match ty.and_then(|ty| ty.kind.as_ref()) {
                Some(v1::r#type::Kind::Array(_)) => Wire::Vector(Element::Table(None)),
                _ => Wire::Table(None),
            },
        }
    }

    fn wire_table(&self, index: u32) -> Option<&'a str> {
        self.tables()
            .get(index as usize)
            .map(|table| table.name.as_str())
    }

    /// The name of the enum of `shape`, and the name of its member of value 0.
    fn clash_enum(&self, shape: &'a v1::FbEnum) -> (&'a str, &'a str) {
        let Some(reference) = shape.r#type.as_ref() else {
            return ("", "");
        };
        let index = reference.index as usize;
        let declaration = if reference.foreign {
            self.model
                .foreign
                .get(index)
                .and_then(|foreign| foreign.declaration.as_ref())
        } else {
            self.model.declarations.get(index)
        };
        let Some(declaration) = declaration else {
            return ("", "");
        };
        let zero = match &declaration.kind {
            Some(v1::declaration::Kind::Enum(shape)) => shape
                .values
                .iter()
                .find(|value| value.value == 0)
                .and_then(|value| value.name.as_ref())
                .map_or("", |name| name.declared.as_str()),
            _ => "",
        };
        (declared_name(declaration), zero)
    }
}

/// Whether `flatc` writes `create<S>` for the table: no field after the first
/// is a table. The first field is the one of id 0, which the placeholder of a
/// retired ordinal can be.
fn has_create(table: &Table<'_>) -> bool {
    !table
        .fields
        .iter()
        .any(|field| field.id > 0 && matches!(field.wire, Wire::Table(_)))
}

/// The struct or union that the schema names at a field of type `ty`: the type
/// itself, or the element of its vector. A map and a tuple name a table that
/// the schema generates.
fn referenced(ty: &v1::Type) -> Option<&str> {
    match ty.kind.as_ref()? {
        v1::r#type::Kind::Named(reference) => Some(&reference.reference),
        v1::r#type::Kind::Array(array) => referenced(array.element.as_deref()?),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::{file_name, helper};

    /// The names `flatc` 25.12.19 gives the files and the helpers.
    #[test]
    fn file_and_helper_names_are_those_of_flatc() {
        for (name, file) in [
            ("AB", "ab"),
            ("Ab", "ab"),
            ("FooBar", "foo-bar"),
            ("Foo_bar", "foo-bar"),
            ("HttpX", "http-x"),
            ("HTTPX", "httpx"),
            ("A1", "a1"),
            ("A_1", "a1"),
            ("A_", "a-"),
            ("IOrdinal_", "iordinal-"),
            ("XUnion", "xunion"),
        ] {
            assert_eq!(file_name(name), file, "{name}");
        }
        assert_eq!(helper("a", "array"), "aArray");
        assert_eq!(helper("a_", "array"), "a_array");
        assert_eq!(helper("a1", "length"), "a1Length");
    }
}
