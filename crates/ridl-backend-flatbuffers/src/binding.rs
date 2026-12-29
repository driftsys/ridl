//! What `flatc` binds each reference of a schema to, and the spelling of a
//! reference it cannot read or binds to the wrong declaration.
//!
//! From the namespace `a.b`, `flatc` looks a name `n` up as `a.b.n`, `a.n` and
//! `n`, whether or not `n` has dots, and it looks in all three for an enum or a
//! union before it looks for a table. So a qualified name can be bound to a
//! declaration of a third package, without an error. The schema syntax has no
//! absolute name, but a reference to a declaration of a package that shares
//! leading segments with the referencing one can be written without them.

use std::cell::OnceCell;
use std::collections::{BTreeSet, HashMap, HashSet};

use ridl_ir::codegen;
use ridl_ir::v2;

use crate::{Emitted, GenerateError, emit_declarations, is_fbs_scalar_keyword};

/// Which of `flatc`'s two symbol tables a declaration is in.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Symbol {
    Enum,
    Table,
}

/// The name a schema line declares. A union is in `flatc`'s table of enums.
fn declaration(line: &str) -> Option<(&str, Symbol)> {
    let (symbol, rest) = if let Some(rest) = line.strip_prefix("table ") {
        (Symbol::Table, rest)
    } else {
        let rest = line
            .strip_prefix("enum ")
            .or_else(|| line.strip_prefix("union "))?;
        (Symbol::Enum, rest)
    };
    Some((rest.split(' ').next()?, symbol))
}

/// The type names that a schema line references: the type of a field, or each
/// arm of a union.
fn referenced(line: &str) -> Vec<&str> {
    let types: Vec<&str> = if let Some(rest) = line.strip_prefix("union ") {
        let arms = rest.split_once('{').map_or("", |(_, arms)| arms);
        arms.trim_end_matches('}')
            .split(',')
            .filter_map(|arm| arm.split_once(':'))
            .map(|(_, ty)| ty)
            .collect()
    } else if line.contains(" (id: ") && !line.trim_start().starts_with("//") {
        line.split_once(": ")
            .map(|(_, ty)| ty)
            .into_iter()
            .collect()
    } else {
        Vec::new()
    };
    types
        .into_iter()
        .filter_map(|ty| ty.trim().split(' ').next())
        .map(|ty| ty.trim_matches(['[', ']']))
        .collect()
}

/// A built-in type at the start of a spelling prevents `flatc` from
/// looking up the name, even when more segments follow.
fn leading_type(spelling: &str) -> Option<&str> {
    let first = spelling.split('.').next()?;
    (is_fbs_scalar_keyword(first) || first == "string").then_some(first)
}

/// What the schema of another package declares and includes.
#[derive(Default)]
struct Schema {
    declarations: HashMap<String, Symbol>,
    includes: BTreeSet<String>,
}

/// The other packages of a workspace, each emitted on first use. A package
/// whose declarations cannot be emitted contributes no names or includes.
struct Schemas<'a> {
    others: &'a [&'a v2::Package],
    emitted: HashMap<&'a str, OnceCell<Schema>>,
}

impl<'a> Schemas<'a> {
    fn new(others: &'a [&'a v2::Package]) -> Self {
        let emitted = others
            .iter()
            .map(|other| (other.name.as_str(), OnceCell::new()))
            .collect();
        Self { others, emitted }
    }

    fn get(&self, package: &str) -> Option<&Schema> {
        let cell = self.emitted.get(package)?;
        Some(cell.get_or_init(|| {
            let none = HashSet::new();
            self.others
                .iter()
                .find(|other| other.name == package)
                .and_then(|other| {
                    let model = codegen::lower(other, self.others);
                    emit_declarations(other, self.others, &model, &none).ok()
                })
                .map(|emitted| Schema {
                    declarations: emitted
                        .body
                        .lines()
                        .filter_map(declaration)
                        .map(|(name, symbol)| (name.to_string(), symbol))
                        .collect(),
                    includes: emitted.includes,
                })
                .unwrap_or_default()
        }))
    }

    /// Whether the schema that includes the files `includes` reads the schema
    /// of `package`, directly or through other files.
    fn reaches(&self, includes: &BTreeSet<String>, package: &str) -> bool {
        let mut seen = HashSet::new();
        let mut files: Vec<&str> = includes.iter().map(String::as_str).collect();
        while let Some(file) = files.pop() {
            let Some(name) = file.strip_suffix(".fbs") else {
                continue;
            };
            if name == package {
                return true;
            }
            if seen.insert(name)
                && let Some(schema) = self.get(name)
            {
                files.extend(schema.includes.iter().map(String::as_str));
            }
        }
        false
    }
}

/// The schema that is being written, as far as `flatc` has read it.
struct Reading<'a> {
    package: &'a str,
    declared: HashMap<&'a str, Symbol>,
    schemas: Schemas<'a>,
}

impl Reading<'_> {
    /// The declaration of `name` in `package` that `flatc` can have read at
    /// this point.
    ///
    /// Another package's schema counts also where this one does not include it,
    /// because a third schema can include that file first. A schema that
    /// includes this one is the exception: `flatc` always reads it afterwards.
    /// Two schemas cannot include each other, because TYPL-004 refuses a
    /// circular import.
    fn symbol(&self, package: &str, name: &str) -> Option<Symbol> {
        if package == self.package {
            return self.declared.get(name).copied();
        }
        let schema = self.schemas.get(package)?;
        let symbol = *schema.declarations.get(name)?;
        (!self.schemas.reaches(&schema.includes, self.package)).then_some(symbol)
    }

    /// The package and the name that `flatc` binds `spelling` to, where the
    /// reference means `name` of `package`, a declaration in `symbol`.
    fn binds(
        &self,
        spelling: &str,
        package: &str,
        name: &str,
        symbol: Option<Symbol>,
    ) -> Option<(String, String)> {
        let mut namespace = Some(self.package);
        let mut candidates = Vec::new();
        while let Some(prefix) = namespace {
            candidates.push(format!("{prefix}.{spelling}"));
            namespace = prefix.rsplit_once('.').map(|(parent, _)| parent);
        }
        candidates.push(spelling.to_string());
        let found: Vec<(&str, &str, Symbol)> = candidates
            .iter()
            .filter_map(|candidate| candidate.rsplit_once('.'))
            .filter_map(|(at, last)| {
                // The target of another package is in an included file.
                let symbol = if at == package && last == name && at != self.package {
                    symbol
                } else {
                    self.symbol(at, last)
                };
                symbol.map(|symbol| (at, last, symbol))
            })
            .collect();
        found
            .iter()
            .find(|(_, _, symbol)| *symbol == Symbol::Enum)
            .or_else(|| found.first())
            .map(|(at, last, _)| (at.to_string(), last.to_string()))
    }
}

/// The spellings of `name` of `target`, written in `package`, without the
/// leading segments that the two package names share. The fully qualified one
/// is first.
fn spellings(package: &str, target: &str, name: &str) -> Vec<String> {
    let segments: Vec<&str> = target.split('.').collect();
    let shared = package
        .split('.')
        .zip(&segments)
        .take_while(|(a, b)| a == *b)
        .count();
    (0..=shared)
        .map(|from| {
            let mut spelling = segments[from..].to_vec();
            spelling.push(name);
            spelling.join(".")
        })
        .collect()
}

/// Keep the initial spelling where it binds the intended declaration.
/// Otherwise try each readable spelling before refusing the reference.
pub(crate) fn bind_references(
    package: &v2::Package,
    others: &[&v2::Package],
    emitted: &Emitted,
) -> Result<String, GenerateError> {
    let own: HashMap<&str, Symbol> = emitted.body.lines().filter_map(declaration).collect();
    let mut reading = Reading {
        package: &package.name,
        declared: HashMap::new(),
        schemas: Schemas::new(others),
    };
    let mut out = String::with_capacity(emitted.body.len());
    for line in emitted.body.split_inclusive('\n') {
        let text = line.trim_end_matches('\n');
        if let Some((name, symbol)) = declaration(text) {
            reading.declared.insert(name, symbol);
        }
        // The references of a line are rewritten from the last one, so that
        // the earlier positions stay valid.
        let mut written = line.to_string();
        for spelling in referenced(text).into_iter().rev() {
            let (target, name) = match spelling.rsplit_once('.') {
                Some(parts) => parts,
                None if own.contains_key(spelling) && leading_type(spelling).is_none() => {
                    (reading.package, spelling)
                }
                None => continue,
            };
            let symbol = if target == reading.package {
                own.get(name).copied()
            } else {
                others
                    .iter()
                    .filter(|other| other.name == target)
                    .flat_map(|other| &other.decls)
                    .find(|decl| decl.name == name)
                    .map(|decl| match decl.kind {
                        Some(v2::decl::Kind::EnumDef(_)) => Symbol::Enum,
                        _ => Symbol::Table,
                    })
            };
            let full = format!("{target}.{name}");
            let right = |spelling: &str| {
                leading_type(spelling).is_none()
                    && match reading.binds(spelling, target, name, symbol) {
                        Some((at, last)) => at == target && last == name,
                        // `flatc` resolves a later declaration of this schema from its
                        // short or its full name only.
                        None => target == reading.package && (spelling == name || spelling == full),
                    }
            };
            if right(spelling) {
                continue;
            }
            let Some(other) = spellings(reading.package, target, name)
                .into_iter()
                .find(|other| right(other))
            else {
                return Err(refusal(
                    reading,
                    &package.decls,
                    spelling,
                    target,
                    name,
                    symbol,
                ));
            };
            let start = spelling.as_ptr() as usize - text.as_ptr() as usize;
            written.replace_range(start..start + spelling.len(), &other);
        }
        out.push_str(&written);
    }
    Ok(out)
}

/// The refusal of a reference to `name` of `target`, written `spelling`, that
/// no spelling binds. Report why the fully qualified name fails.
fn refusal<'a>(
    mut reading: Reading<'a>,
    decls: &[v2::Decl],
    spelling: &str,
    target: &str,
    name: &'a str,
    symbol: Option<Symbol>,
) -> GenerateError {
    let package = reading.package;
    let full = format!("{target}.{name}");
    let local_scalar = target == package && is_fbs_scalar_keyword(name);
    // Only a struct or union gives its own name to a table. A scalar can
    // share a generated table's name without declaring that table.
    let local_table = target == package && symbol == Some(Symbol::Table);
    let declared_table = local_table
        && decls.iter().any(|decl| {
            decl.name == name
                && matches!(
                    decl.kind,
                    Some(v2::decl::Kind::StructDef(_) | v2::decl::Kind::UnionDef(_))
                )
        });
    if let Some(first) = leading_type(target) {
        let mut message = format!(
            "package `{package}`: `{full}` cannot be referenced in the FlatBuffers schema: \
             flatc reads the package segment `{first}` as a type. "
        );
        if local_scalar {
            message.push_str(&format!(
                "flatc reads the short name as the scalar `{name}`. "
            ));
        }
        if !declared_table {
            message.push_str("Rename the package segment.");
            return GenerateError { message };
        }
        // Check the suggested order before reporting it. Another package
        // can still take a relative name after the local table is declared.
        if reading.declared.insert(name, Symbol::Table).is_none()
            && spellings(package, target, name).iter().any(|candidate| {
                leading_type(candidate).is_none()
                    && reading
                        .binds(candidate, target, name, symbol)
                        .is_some_and(|(at, last)| at == target && last == name)
            })
        {
            message.push_str(&format!(
                "Declare `{name}` before this use, rename the declaration, or rename the package segment."
            ));
        } else {
            message.push_str("Rename the declaration or the package segment.");
        }
        return GenerateError { message };
    }
    let taker = |spelling: &str| {
        reading
            .binds(spelling, target, name, symbol)
            .map(|(at, _)| at)
            .filter(|at| at != target)
    };
    let mut reasons = Vec::new();
    if local_scalar {
        reasons.push(format!("flatc reads the short name as the scalar `{name}`"));
    } else if spelling != full
        && let Some(other) = taker(spelling)
    {
        reasons.push(format!(
            "flatc reads the short name as the `{name}` of package `{other}`"
        ));
    }
    if let Some(other) = taker(&full) {
        reasons.push(format!(
            "package `{other}` takes the qualified name `{full}`"
        ));
    }
    let reference = if local_scalar { name } else { &full };
    let advice = if local_table && !declared_table {
        "Rename the first package segment."
    } else {
        "Rename the declaration."
    };
    GenerateError {
        message: format!(
            "package `{package}`: `{reference}` cannot be referenced in the FlatBuffers schema: {}. {advice}",
            reasons.join(", and ")
        ),
    }
}
