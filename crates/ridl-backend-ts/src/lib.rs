//! IR v2 package to TypeScript source (ADR-0008 decision 7).
//!
//! The typl surface of a [`v2::Package`] is realized as one TypeScript module
//! per package. The TypeScript language layer, fixed by this backend (typl
//! reference Appendix D):
//!
//! - **Named scalar** — a branded type,
//!   `export type Speed = number & { readonly __ridl: 'veh.common.Speed' };`,
//!   so nominal identity survives TypeScript's structural typing (typl §5.7),
//!   and a constructor `makeSpeed` that checks the constraints and throws a
//!   `ConstraintError` of `@driftsys/ridl-runtime`, with an unchecked form
//!   `makeSpeedUnchecked` when a check exists. An `internal` scalar has no
//!   constructor.
//!   The brand base follows the backing: float and narrow integers are
//!   `number`; U64/I64 widths are `bigint` — a value past 2^53 has no exact
//!   `number` form; boolean/string map directly; bytes is `Uint8Array`.
//! - **Constant** — `export const MAX_SPEED = 250.0;` (`as const` for
//!   strings). A constant of a bigint-branded type is an `n`-suffixed
//!   literal.
//! - **Struct** — `export interface`, optional fields as `name?:`, reserved
//!   tombstones occupy an ordinal but emit no property (typl §7.4).
//! - **Enum** — `export enum` with the declared discriminants. TypeScript
//!   enums are number-valued, so a discriminant beyond
//!   `Number.MAX_SAFE_INTEGER` is [`GenerateError::Unrepresentable`]. This enum
//!   discriminant refusal is reachable only from hand-built IR: TYPL-225
//!   rejects declared live values outside int32 in source.
//!   An `open` enum adds `<Name>Value = <Name> | { readonly unknown: number }`,
//!   the type of a field of it.
//! - **Enumset** — a branded number plus a `<Name>Bits` const object
//!   (typl §9). U64/I64 widths brand `bigint`: JS number bitwise operators
//!   truncate to 32 bits, so a narrow-branded set past bit 31 would be
//!   silently wrong and is rejected instead.
//!   An `open` set adds `unknownBits` to `<Name>Bits`.
//! - **Union** — a discriminated union of `{ kind: '<arm>'; value: T }`
//!   members (typl §10).
//! - **Tuple** — an inline object type with the named fields (typl §11).
//! - **Array** — `readonly T[]`, bounds in a JSDoc `@bounds` tag.
//! - **Map** — `ReadonlyArray<readonly [K, V]>`, deterministic entry order
//!   (the Rust `Vec<(K, V)>` decision carried over, typl §12.2).
//! - **Bare `integer` primitive** in field position — `bigint`: it carries no
//!   width, so there is no proof the value fits 2^53.
//! - **Docs** — TSDoc read from the codegen model (ADR-0028): the doc text
//!   with each local link as `{@link Name}` (or `{@link t.Name}` in a codec
//!   stream method), or a code span of the qualified name
//!   when the target is not an item of this module; the rules as a `Rules:`
//!   list under `@remarks`; then the `@unit`, `@range` and `@bounds` tags,
//!   `@see`, `@since` and `@deprecated` (typl §14). `internal` declarations
//!   stay module-local — no `export` (ADR-0002 §8).
//! - **Cross-package reference** `pkg.Name` — a namespace import
//!   `import * as pkg_name from './pkg.name.js';`, one module per package.
//!
//! Generated code writes each JavaScript global it uses as
//! `globalThis.<Name>`, because a declaration of the package may take the same
//! name, for example `struct Uint8Array`.
//!
//! Init derivation mirrors the Rust backend's `Default` derivation
//! (`crates/ridl-backend-rust/src/defaults.rs`): one `export function init<Name>()` per
//! declaration whose init is transitively derivable, following the
//! leaf-recursion rule — the IR `InitValue.derivable` flag on a
//! composite-typed field is a one-level flag, so same-package composite
//! references are re-checked by recursion, with a cycle guard (C1b).
//!
//! The emitter is a plain string emitter: deterministic, stable source-order
//! output, and total — every failure is a [`GenerateError`], never a panic
//! (ADR-0004 section 5). The types module `<base>.ts` writes typl names as
//! declared, with no escaping. Property names admit any identifier, reserved
//! words included. The codec module `<base>.codec.ts` names `flatc`'s output
//! too, and follows the renames of `flatc` that `codec.rs` lists ("Names that
//! `flatc` renames"). Some names whose generated TypeScript does not type-check
//! are refused with a [`GenerateError`]; "Refused names" in
//! `docs/design/ts-codec-table.md` lists them.

use ridl_ir::codegen::v1;
use ridl_ir::step::{FloatStepPlan, prepare_float_step};
use ridl_ir::v2;
use std::cell::RefCell;
use std::collections::{BTreeSet, HashMap, HashSet};

/// The generated TypeScript for one package: one module per package.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GeneratedTs {
    pub source: String,
}

/// A failure to generate code from a package. Carried as a value so codegen
/// stays total: no stage panics (ADR-0004 section 5).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum GenerateError {
    /// The package contains a construct with no sound TypeScript
    /// representation; the message names the declaration and the reason.
    Unrepresentable(String),
}

/// The largest integer TypeScript's `number` holds exactly
/// (`Number.MAX_SAFE_INTEGER`, 2^53 - 1).
const MAX_SAFE_INTEGER: u64 = 9_007_199_254_740_991;

/// Generates the TypeScript module for `package`: the typl surface, in
/// declaration order. An interface and its interactions emit nothing.
///
/// The doc comments are read from the codegen model of `package` lowered
/// alone, so a doc link to a declaration of another package renders as a
/// code span; the backend contract reads the doc comments from the request's
/// model instead, which holds the foreign declarations the package reaches.
///
/// The call is total: it returns [`GenerateError`] rather than panicking.
pub fn generate(package: &v2::Package) -> Result<GeneratedTs, GenerateError> {
    generate_with(package, &ridl_ir::codegen::lower(package, &[]))
}

/// [`generate`] with the doc comments read from `model`, the codegen model of
/// `package`.
pub(crate) fn generate_with(
    package: &v2::Package,
    model: &v1::Model,
) -> Result<GeneratedTs, GenerateError> {
    generate_named(package, model, &package.name)
}

/// [`generate_with`] for a module that is written as `<artifact_base>.ts`,
/// which a refusal names.
pub(crate) fn generate_named(
    package: &v2::Package,
    model: &v1::Model,
    artifact_base: &str,
) -> Result<GeneratedTs, GenerateError> {
    check_constructor_names(package)?;
    // A doc link resolves only to an item this module emits or imports, and
    // both sets are known only once every declaration is emitted. A first
    // pass collects them, and its output is discarded.
    let probe = Ctx {
        artifact_base,
        ..Ctx::new(package, model, Output::default())
    };
    emit_all(&probe)?;
    let output = Output {
        imports: probe.imports.take(),
        emitted: probe.emitted.take(),
    };
    let ctx = Ctx {
        artifact_base,
        ..Ctx::new(package, model, output)
    };
    let blocks = emit_all(&ctx)?;

    let mut source = String::new();
    let imports = ctx.imports.borrow();
    let has_checks = package.decls.iter().any(|decl| {
        decl.visibility != v2::Visibility::Internal as i32
            && matches!(&decl.kind, Some(v2::decl::Kind::TypeDef(td)) if !scalar_checks(td, &decl.name).is_empty())
    });
    if has_checks {
        source.push_str(&format!(
            "import * as {RUNTIME} from '@driftsys/ridl-runtime';\n"
        ));
    }
    for import in imports.iter() {
        source.push_str(&format!(
            "import * as {} from './{}.js';\n",
            package_alias(import),
            import
        ));
    }
    if (has_checks || !imports.is_empty()) && !blocks.is_empty() {
        source.push('\n');
    }
    source.push_str(&blocks.join("\n"));
    Ok(GeneratedTs { source })
}

/// The blocks of every declaration of the package, in declaration order.
fn emit_all(ctx: &Ctx) -> Result<Vec<String>, GenerateError> {
    let mut blocks: Vec<String> = Vec::new();
    for decl in ctx.decls_in_order {
        emit_decl(ctx, decl, &mut blocks)?;
    }
    Ok(blocks)
}

/// What the module holds, as a doc link needs it: the packages it imports and
/// the names of the declarations it emits.
#[derive(Default)]
struct Output {
    imports: BTreeSet<String>,
    emitted: HashSet<String>,
}

// ---------------------------------------------------------------------------
// Package context — same-package name lookups for the leaf-recursion rules.
// ---------------------------------------------------------------------------

/// Read-only view of a package indexed by declaration name, so the emitter
/// and the init-derivation pass can resolve a same-package reference to its
/// declaration (cross-package references stay unresolved by design — this
/// backend generates one package at a time).
struct Ctx<'a> {
    package: &'a str,
    /// The name of the module without `.ts`, for a refusal. It is the package
    /// name unless [`generate_named`] sets it.
    artifact_base: &'a str,
    decls_in_order: &'a [v2::Decl],
    decls: HashMap<&'a str, &'a v2::Decl>,
    /// The codegen model of the package, which every doc fact is read from.
    model: &'a v1::Model,
    /// The model's declarations by declared name.
    documented: HashMap<&'a str, &'a v1::Declaration>,
    /// What a doc link may resolve to: the imports and the declarations of
    /// the module, from the first pass of [`generate_with`].
    output: Output,
    /// Namespace prefix for local declaration links in this output module.
    local_doc_namespace: &'static str,
    /// The declarations emitted so far; [`generate_with`] reads it after its
    /// first pass.
    emitted: RefCell<HashSet<String>>,
    /// The set of declaration names currently being expanded by the
    /// init-derivation recursion. It guards against a cyclic IR: a
    /// same-package composite that reaches itself would otherwise recurse
    /// forever (C1b).
    visiting: RefCell<HashSet<String>>,
    /// External packages referenced by emitted code, collected during
    /// emission; a `BTreeSet` keeps the import lines sorted and
    /// deterministic.
    imports: RefCell<BTreeSet<String>>,
}

impl<'a> Ctx<'a> {
    fn new(package: &'a v2::Package, model: &'a v1::Model, output: Output) -> Self {
        let decls = package
            .decls
            .iter()
            .map(|decl| (decl.name.as_str(), decl))
            .collect();
        let documented = model
            .declarations
            .iter()
            .map(|decl| (declared(decl.name.as_ref()), decl))
            .collect();
        Ctx {
            package: &package.name,
            artifact_base: &package.name,
            decls_in_order: &package.decls,
            decls,
            model,
            documented,
            output,
            local_doc_namespace: "",
            emitted: RefCell::new(HashSet::new()),
            visiting: RefCell::new(HashSet::new()),
            imports: RefCell::new(BTreeSet::new()),
        }
    }

    /// The declaration named `name` in this package, or `None` for a
    /// cross-package (dotted) or unknown reference.
    fn lookup(&self, name: &str) -> Option<&'a v2::Decl> {
        self.decls.get(name).copied()
    }

    /// Marks `name` as being expanded by the init recursion. Returns `true`
    /// when it was newly inserted, `false` when it is already on the
    /// expansion stack — a reference cycle the caller must not recurse into.
    fn enter_init(&self, name: &str) -> bool {
        self.visiting.borrow_mut().insert(name.to_string())
    }

    /// Removes `name` from the init-recursion expansion stack, balancing a
    /// prior [`enter_init`](Ctx::enter_init) that returned `true`.
    fn leave_init(&self, name: &str) {
        self.visiting.borrow_mut().remove(name);
    }

    /// The TypeScript reference for a resolved type reference: the bare name
    /// for a same-package reference, `pkg_alias.Name` (with the namespace
    /// import registered) for a cross-package `pkg.Name` reference.
    fn type_ref(&self, reference: &str) -> String {
        let suffix = if self.is_open_enum(reference) {
            "Value"
        } else {
            ""
        };
        match reference.rsplit_once('.') {
            Some((package, name)) => {
                self.imports.borrow_mut().insert(package.to_string());
                format!("{}.{}{suffix}", package_alias(package), name)
            }
            None => format!("{reference}{suffix}"),
        }
    }

    /// Whether `reference` names an open enum of this package or of one the
    /// model reaches. A value of an open enum has the type `<Name>Value`.
    fn is_open_enum(&self, reference: &str) -> bool {
        match reference.rsplit_once('.') {
            Some((package, name)) => self.model.foreign.iter().any(|foreign| {
                foreign.package == package
                    && foreign.declaration.as_ref().is_some_and(|declaration| {
                        declared(declaration.name.as_ref()) == name
                            && matches!(
                                &declaration.kind,
                                Some(v1::declaration::Kind::Enum(enum_def)) if enum_def.open
                            )
                    })
            }),
            None => matches!(
                self.lookup(reference).and_then(|decl| decl.kind.as_ref()),
                Some(v2::decl::Kind::EnumDef(enum_def)) if enum_def.open
            ),
        }
    }

    /// The cross-package init-function call `pkg_alias.initName()`, with the
    /// namespace import registered.
    fn cross_package_init_call(&self, package: &str, name: &str) -> String {
        self.imports.borrow_mut().insert(package.to_string());
        format!("{}.init{}()", package_alias(package), name)
    }
}

/// The namespace-import alias for a package name: dots become underscores
/// (`ridl.std` imports as `ridl_std`).
fn package_alias(package: &str) -> String {
    package.replace('.', "_")
}

// ---------------------------------------------------------------------------
// Refused names (docs/design/ts-codec-table.md, "Refused names").
// ---------------------------------------------------------------------------

/// The words TypeScript refuses where a type is declared.
const DECLARED_TYPE_WORDS: [&str; 41] = [
    "any",
    "await",
    "bigint",
    "break",
    "catch",
    "class",
    "continue",
    "debugger",
    "default",
    "delete",
    "do",
    "export",
    "extends",
    "finally",
    "implements",
    "in",
    "instanceof",
    "never",
    "new",
    "null",
    "number",
    "object",
    "private",
    "protected",
    "public",
    "return",
    "static",
    "super",
    "switch",
    "symbol",
    "this",
    "throw",
    "try",
    "typeof",
    "undefined",
    "unknown",
    "var",
    "void",
    "while",
    "with",
    "yield",
];

/// The words TypeScript declares a type with, and refuses where the bare name
/// is then written as the type.
const REFERRED_TYPE_WORDS: [&str; 4] = ["infer", "keyof", "readonly", "unique"];

/// The words TypeScript refuses as the name of a constant of a module.
pub(crate) const CONSTANT_WORDS: [&str; 35] = [
    "arguments",
    "await",
    "break",
    "catch",
    "class",
    "continue",
    "debugger",
    "default",
    "delete",
    "do",
    "eval",
    "export",
    "extends",
    "finally",
    "implements",
    "in",
    "instanceof",
    "new",
    "null",
    "private",
    "protected",
    "public",
    "return",
    "static",
    "super",
    "switch",
    "this",
    "throw",
    "try",
    "typeof",
    "var",
    "void",
    "while",
    "with",
    "yield",
];

/// Refuses a declaration whose name, with what the declaration itself says,
/// makes `<base>.ts` fail to type-check in every package. `has_init` says
/// whether the module writes an `init<Name>` function for it.
fn check_declared_name(ctx: &Ctx, decl: &v2::Decl, has_init: bool) -> Result<(), GenerateError> {
    let name = decl.name.as_str();
    let internal = decl.visibility == v2::Visibility::Internal as i32;
    // `refers` is whether the module writes the bare name as a type: in the
    // constructor of a scalar, or in the `init<Name>` function.
    let (kind, refers) = match &decl.kind {
        Some(v2::decl::Kind::ConstDef(_)) => ("constant", false),
        Some(v2::decl::Kind::TypeDef(_)) => ("scalar", has_init || !internal),
        Some(v2::decl::Kind::StructDef(_)) => ("struct", has_init),
        Some(v2::decl::Kind::UnionDef(_)) => ("union", has_init),
        Some(v2::decl::Kind::EnumDef(_)) => ("enum", true),
        Some(v2::decl::Kind::EnumSetDef(_)) => ("enumset", true),
        _ => return Ok(()),
    };
    let refused = if kind == "constant" {
        CONSTANT_WORDS.contains(&name)
    } else {
        DECLARED_TYPE_WORDS.contains(&name) || (refers && REFERRED_TYPE_WORDS.contains(&name))
    };
    if refused {
        return Err(GenerateError::Unrepresentable(format!(
            "the TypeScript emit refuses {kind} `{name}` of package `{}`: `{}.ts` does not \
             type-check with this name",
            ctx.package, ctx.artifact_base
        )));
    }
    Ok(())
}

// ---------------------------------------------------------------------------
// Declaration emission.
// ---------------------------------------------------------------------------

fn emit_decl(ctx: &Ctx, decl: &v2::Decl, blocks: &mut Vec<String>) -> Result<(), GenerateError> {
    let before = blocks.len();
    match &decl.kind {
        Some(v2::decl::Kind::TypeDef(td)) => blocks.push(emit_type_def(ctx, decl, td)),
        Some(v2::decl::Kind::ConstDef(cd)) => {
            if let Some(block) = emit_const(ctx, decl, cd)? {
                blocks.push(block);
            }
        }
        Some(v2::decl::Kind::StructDef(sd)) => blocks.push(emit_struct(ctx, decl, sd)?),
        Some(v2::decl::Kind::EnumDef(ed)) => blocks.push(emit_enum(ctx, decl, ed)?),
        Some(v2::decl::Kind::EnumSetDef(esd)) => blocks.push(emit_enum_set(ctx, decl, esd)?),
        Some(v2::decl::Kind::UnionDef(ud)) => blocks.push(emit_union(ctx, decl, ud)),
        // Interaction kinds and tombstones belong to the ridl layer inside
        // interfaces (task 14); at package level they carry nothing to emit.
        Some(_) | None => return Ok(()),
    }
    let emitted = blocks.len() > before;
    if emitted {
        ctx.emitted.borrow_mut().insert(decl.name.clone());
    }

    let init_fn = init_function(ctx, decl);
    if emitted {
        check_declared_name(ctx, decl, init_fn.is_some())?;
    }
    if let Some(init_fn) = init_fn {
        blocks.push(init_fn);
    }
    Ok(())
}

/// A named scalar type becomes a branded type (typl §5.7): the structural
/// base intersected with a unique literal-typed marker property, so two
/// scalars with the same base stay non-assignable.
fn emit_type_def(ctx: &Ctx, decl: &v2::Decl, td: &v2::TypeDef) -> String {
    let constructor = scalar_constructor(ctx, decl, td);
    let parts = ctx.decl_parts(decl);
    let text = if constructor.is_some() {
        format!(
            "{}{}Build a value with `make{}`.",
            linked(ctx, parts.doc, parts.links),
            if parts.doc.is_empty() { "" } else { "\n\n" },
            decl.name
        )
    } else {
        linked(ctx, parts.doc, parts.links)
    };
    // Resolve source links before appending text so an invalid source offset
    // cannot become valid within the added constructor sentence.
    let doc = jsdoc(
        ctx,
        "",
        &TsDocParts {
            doc: &text,
            links: &[],
            ..parts
        },
        &type_def_tags(td),
    );
    let export = export_kw(decl.visibility);
    let base = scalar_base(td);
    let brand = ts_string(&format!("{}.{}", ctx.package, decl.name));
    let mut source = format!(
        "{doc}{export}type {name} = {base} & {{ readonly __ridl: {brand} }};\n",
        name = decl.name
    );
    if let Some(constructor) = constructor {
        source.push('\n');
        source.push_str(&constructor);
    }
    source
}

/// One check of a constructor: the condition that refuses a value,
/// the rule it breaks, and the constraint text of the message.
struct Check {
    rule: &'static str,
    condition: String,
    constraint: String,
}

impl Check {
    fn range(condition: String, constraint: String) -> Self {
        Self {
            rule: "range",
            condition,
            constraint,
        }
    }
}

/// The binding of the namespace import of `@driftsys/ridl-runtime` in a
/// generated module. `$` cannot occur in a RIDL name or in a package alias, so
/// no declaration can take the binding.
pub(crate) const RUNTIME: &str = "$rt";

/// The checks of a scalar in contract order. A string or bytes scalar checks
/// its length, then a string checks its pattern. A number checks its range,
/// then its step. Bigint-backed integers
/// check both bounds of the declared range intersected with the language
/// domain: i64 for I64, and 0 through i64::MAX for U64. TypeScript bigint has
/// no finite backing limit, unlike Rust's i64 parameter. Number-backed
/// integers must be safe and check the declared bounds.
fn scalar_checks(td: &v2::TypeDef, name: &str) -> Vec<Check> {
    let backing = backing_scalar(td);
    if matches!(backing, ScalarBacking::String | ScalarBacking::Bytes) {
        return text_checks(td, name, backing == ScalarBacking::String);
    }
    let integer = backing == ScalarBacking::Integer;
    if !integer && backing != ScalarBacking::Float {
        return Vec::new();
    }
    let mut checks = Vec::new();
    if integer && is_wide(td) {
        let domain_min =
            if td.width == Some(v2::type_def::Width::IntWidth(v2::IntWidth::U64 as i32)) {
                0
            } else {
                i64::MIN
            };
        let c = td.constraint.as_ref();
        let min = c
            .and_then(|c| c.min.as_deref())
            .and_then(|min| min.parse::<i64>().ok())
            .unwrap_or(domain_min)
            .max(domain_min);
        let max = c
            .and_then(|c| c.max.as_deref())
            .and_then(|max| max.parse::<i64>().ok())
            .unwrap_or(i64::MAX);
        let range = format!("[{min}..{max}]");
        checks.push(Check::range(format!("value < {min}n"), range.clone()));
        checks.push(Check::range(format!("value > {max}n"), range));
        checks.extend(step_check(td));
        return checks;
    }
    if integer {
        checks.push(Check::range(
            "!globalThis.Number.isSafeInteger(value)".to_string(),
            "a safe integer".to_string(),
        ));
    }
    let Some(c) = &td.constraint else {
        return checks;
    };
    let range = format!(
        "[{}..{}]",
        c.min.as_deref().unwrap_or(""),
        c.max.as_deref().unwrap_or("")
    );
    if !integer && (c.min.is_some() || c.max.is_some()) {
        checks.push(Check::range(
            "!globalThis.Number.isFinite(value)".to_string(),
            range.clone(),
        ));
    }
    if let Some(min) = &c.min {
        checks.push(Check::range(format!("value < {min}"), range.clone()));
    }
    // Safe number integers cannot exceed i64::MAX; bigint bounds are checked above.
    if let Some(max) = c
        .max
        .as_deref()
        .filter(|max| !integer || max.parse::<i64>() != Ok(i64::MAX))
    {
        checks.push(Check::range(format!("value > {max}"), range));
    }
    checks.extend(step_check(td));
    checks
}

/// Whether the module of a named scalar emits `make<Name>Unchecked`: the same
/// condition as a non-empty [`scalar_checks`], read from the codegen model,
/// which the codec module has instead of the IR. A test holds the two equal.
pub(crate) fn scalar_has_unchecked(scalar: &v1::Scalar) -> bool {
    let constraint = scalar.constraint.as_ref();
    let length = constraint.is_some_and(|c| {
        c.len_min.is_some_and(|min| min > 0) || c.len_max.is_some_and(|max| max <= MAX_SAFE_INTEGER)
    });
    match scalar.class() {
        v1::ScalarClass::Integer => true,
        v1::ScalarClass::Float => {
            constraint.is_some_and(|c| c.min.is_some() || c.max.is_some() || c.step.is_some())
        }
        v1::ScalarClass::String => true,
        v1::ScalarClass::Bytes => length,
        _ => false,
    }
}

/// The checks of a string or bytes scalar, in the order of the Rust `check`.
/// A string first checks that it is well-formed (typl §4.4): a lone surrogate is
/// not a Unicode scalar value, and `TextEncoder` would replace it silently. Then
/// both kinds check a positive minimum and the maximum, and a string checks the
/// pattern. A
/// string length counts code points (typl §4.4), as `chars()` does in Rust, and
/// a bytes length counts bytes (typl §5.4). A minimum of 0 is the default bound
/// and cannot be broken, and a maximum beyond the safe number interval cannot
/// be exceeded, so neither emits a comparison. Bytes carry no pattern.
fn text_checks(td: &v2::TypeDef, name: &str, string: bool) -> Vec<Check> {
    let mut checks = Vec::new();
    if string {
        checks.push(Check {
            rule: "utf8",
            condition: format!("!{RUNTIME}.isWellFormedString(value)"),
            constraint: "well-formed text".to_string(),
        });
    }
    let Some(c) = &td.constraint else {
        return checks;
    };
    let length = if string {
        format!("{RUNTIME}.codePointLength(value)")
    } else {
        "value.length".to_string()
    };
    let bounds = format!(
        "[{}..{}]",
        c.len_min.map(|min| min.to_string()).unwrap_or_default(),
        c.len_max.map(|max| max.to_string()).unwrap_or_default()
    );
    let mut length_check = |condition: String| {
        checks.push(Check {
            rule: "length",
            condition,
            constraint: bounds.clone(),
        });
    };
    if let Some(min) = c.len_min.filter(|min| *min > 0) {
        length_check(format!("{length} < {min}"));
    }
    if let Some(max) = c.len_max.filter(|max| *max <= MAX_SAFE_INTEGER) {
        length_check(format!("{length} > {max}"));
    }
    if string {
        for (constant, pattern) in pattern_sources(td, name) {
            checks.push(Check {
                rule: "pattern",
                condition: format!("!{constant}.test(value)"),
                constraint: format!("/{}/", strip_regex_delimiters(pattern)),
            });
        }
    }
    checks
}

/// The constant name and source literal of every string clause, in clause order.
/// Legacy constraints retain their original constant name. Bytes carry no patterns.
fn pattern_sources<'a>(td: &'a v2::TypeDef, name: &str) -> Vec<(String, &'a str)> {
    if backing_scalar(td) != ScalarBacking::String {
        return Vec::new();
    }
    let Some(c) = &td.constraint else {
        return Vec::new();
    };
    let clauses = ridl_ir::pattern::ir_match_clauses(c);
    clauses
        .clauses
        .into_iter()
        .enumerate()
        .filter_map(|(index, clause)| {
            let pattern = clause.pattern?;
            let constant = if clauses.legacy_search {
                format!("__ridlPattern{name}")
            } else {
                format!("__ridlPattern{name}_{index}")
            };
            Some((constant, pattern))
        })
        .collect()
}

/// The step check of a numeric type. The origin of the lattice is the declared
/// minimum, or 0 (typl §4.3). An integer step that is not a positive integer
/// literal has no check: the checker refuses it before IR is built, so only
/// hand-built IR reaches that case.
fn step_check(td: &v2::TypeDef) -> Option<Check> {
    let c = td.constraint.as_ref()?;
    let step = c.step.as_deref()?;
    let origin_text = c.min.as_deref();
    let rule = "step";
    let constraint = format!("step {step} from {}", origin_text.unwrap_or("0"));
    if backing_scalar(td) == ScalarBacking::Integer {
        // The checker refuses `step` on an integer (TYPL-105), so IR that is
        // built by hand is the only way to reach this branch.
        let positive = is_integer_form(step)
            && !step.trim_start_matches('0').is_empty()
            && !step.starts_with('-');
        if !positive {
            return None;
        }
        let origin = origin_text
            .filter(|min| is_integer_form(min))
            .unwrap_or("0");
        let condition = if is_wide(td) {
            format!("(value - {origin}n) % {step}n !== 0n")
        } else if fits_safe_number(step) && fits_safe_number(origin) {
            // Reducing each operand first keeps every intermediate exact:
            // `value - origin` can leave the safe interval when no maximum bounds it.
            format!("((value % {step}) - ({origin} % {step})) % {step} !== 0")
        } else {
            // A literal beyond 2^53 is not exact as a number.
            format!("(globalThis.BigInt(value) - {origin}n) % {step}n !== 0n")
        };
        return Some(Check {
            rule,
            condition,
            constraint,
        });
    }
    let wire32 = td.width == Some(v2::type_def::Width::FloatWidth(v2::FloatWidth::F32 as i32));
    let list = |values: &[f64]| {
        values
            .iter()
            .map(|value| format!("{value:?}"))
            .collect::<Vec<_>>()
            .join(", ")
    };
    let condition = match prepare_float_step(origin_text, step, wire32) {
        FloatStepPlan::Never => format!("{RUNTIME}.offFloatPoints(value, {wire32}, [])"),
        FloatStepPlan::Finite => {
            let checked = if wire32 {
                "globalThis.Math.fround(value)"
            } else {
                "value"
            };
            return Some(Check {
                rule,
                condition: format!("!globalThis.Number.isFinite({checked})"),
                constraint,
            });
        }
        FloatStepPlan::Points(points) => {
            format!(
                "{RUNTIME}.offFloatPoints(value, {wire32}, [{}])",
                list(&points)
            )
        }
        FloatStepPlan::Lattice(l) => format!(
            "{RUNTIME}.offFloatStep(value, {wire32}, [{}])",
            list(&[
                l.factor,
                l.original_step,
                l.step_high,
                l.step_low,
                l.phase_high,
                l.phase_low
            ])
        ),
    };
    Some(Check {
        rule,
        condition,
        constraint,
    })
}

/// Refuses generated constructor names claimed by two scalar declarations.
fn check_constructor_names(package: &v2::Package) -> Result<(), GenerateError> {
    let mut names = HashMap::new();
    for decl in &package.decls {
        let Some(v2::decl::Kind::TypeDef(td)) = &decl.kind else {
            continue;
        };
        let suffixes: &[&str] = if scalar_checks(td, &decl.name).is_empty() {
            &[""]
        } else {
            &["", "Unchecked"]
        };
        for suffix in suffixes {
            let identifier = format!("make{}{suffix}", decl.name);
            let origin = format!("{}.{}", package.name, decl.name);
            if let Some(other) = names.insert(identifier.clone(), origin.clone()) {
                return Err(GenerateError::Unrepresentable(format!(
                    "constructor `{identifier}` of `{origin}` collides with the constructor of `{other}`"
                )));
            }
        }
    }
    Ok(())
}

/// Constructs a brand and checks the constraints of its backing. The unchecked
/// form exists only when a check is emitted, and an `internal` scalar has no
/// constructor. A pattern lives in a module-level
/// `RegExp`, built once.
fn scalar_constructor(ctx: &Ctx, decl: &v2::Decl, td: &v2::TypeDef) -> Option<String> {
    // An `internal` scalar has no constructor: the module would hold a function
    // that nothing calls, which fails `noUnusedLocals`, and the codec module
    // cannot import it.
    if decl.visibility == v2::Visibility::Internal as i32 {
        return None;
    }
    let name = &decl.name;
    let base = scalar_base(td);
    let export = export_kw(decl.visibility);
    let checks = scalar_checks(td, name);
    let throws = if checks.is_empty() {
        ""
    } else {
        " Throws a `ConstraintError` when a checked constraint is broken."
    };
    let mut source = String::new();
    let legacy_search = td
        .constraint
        .as_ref()
        .is_some_and(|c| ridl_ir::pattern::ir_match_clauses(c).legacy_search);
    for (constant, pattern) in pattern_sources(td, name) {
        let (text, flags) = if legacy_search {
            (strip_regex_delimiters(pattern).to_owned(), "")
        } else {
            (
                ridl_ir::pattern::search_engine_text(&ridl_ir::pattern::normalised_pattern(
                    pattern,
                )),
                ", 'u'",
            )
        };
        source.push_str(&format!(
            "const {constant} = new globalThis.RegExp({}{flags});\n\n",
            ts_string(&text)
        ));
    }
    source.push_str(&format!(
        "/** Builds a `{name}`.{throws} */\n{export}function make{name}(value: {base}): {name} {{\n"
    ));
    let qualified = ts_string(&format!("{}.{name}", ctx.package));
    for check in &checks {
        source.push_str(&format!(
            "  if ({}) {{\n    throw new {RUNTIME}.ConstraintError('{}', {qualified}, value, {});\n  }}\n",
            check.condition,
            check.rule,
            ts_string(&check.constraint)
        ));
    }
    source.push_str(&format!("  return value as {name};\n}}\n"));
    if !checks.is_empty() {
        source.push_str(&format!(
            "\n/** Builds a `{name}` without checking a value already known to satisfy its constraints. */\n{export}function make{name}Unchecked(value: {base}): {name} {{\n  return value as {name};\n}}\n"
        ));
    }
    Some(source)
}

/// A constant becomes an `export const` with an inferred literal type
/// (`as const` for strings, so the literal type is kept). A constant whose
/// backing cannot be resolved (a type the model does not hold) or has no
/// literal form (bytes) is skipped rather than mis-typed, mirroring the Rust
/// backend. The type of a constant is never written, so a scalar of another
/// package needs no import.
fn emit_const(
    ctx: &Ctx,
    decl: &v2::Decl,
    cd: &v2::ConstDef,
) -> Result<Option<String>, GenerateError> {
    let doc = jsdoc(ctx, "", &ctx.decl_parts(decl), &[]);
    let export = export_kw(decl.visibility);
    let name = &decl.name;

    // A regex constant declares no type; it holds the pattern source text.
    // The IR stores that text with its typl `/…/` delimiters, which are
    // syntax, not pattern content, so they are stripped before the string
    // value is emitted (M1).
    if let Some(regex) = &cd.regex {
        let pattern = ts_string(strip_regex_delimiters(regex));
        return Ok(Some(format!(
            "{doc}{export}const {name} = {pattern} as const;\n"
        )));
    }

    let Some(type_ref) = cd.type_ref.as_deref() else {
        return Ok(None);
    };

    let value = if let Some((backing, wide)) = scalar_backing_of(ctx, type_ref) {
        match backing {
            ScalarBacking::Float => float_literal(&cd.value),
            ScalarBacking::Integer if wide => bigint_literal(name, &cd.value)?,
            ScalarBacking::Integer => {
                // Defense in depth: the width claims the value is narrow, but
                // a malformed IR could still carry a value past 2^53 — as a
                // `number` literal it would silently round, and TypeScript
                // would compile the wrong value without complaint.
                if !fits_safe_number(&cd.value) {
                    return Err(GenerateError::Unrepresentable(format!(
                        "constant {name}: value {value:?} exceeds Number.MAX_SAFE_INTEGER \
                         but its type claims a narrow (non-64-bit) integer width",
                        value = cd.value
                    )));
                }
                cd.value.clone()
            }
            ScalarBacking::Boolean => bool_literal(&cd.value).to_string(),
            ScalarBacking::String => format!("{} as const", ts_string(&cd.value)),
            ScalarBacking::Bytes => return Ok(None),
        }
    } else if let Some(prim) = primitive_keyword(type_ref) {
        match prim {
            v2::PrimitiveType::Integer => {
                // The value is known here, so the Appendix D footnote applies
                // directly: `number` when it fits 2^53, `bigint` otherwise.
                if fits_safe_number(&cd.value) {
                    cd.value.clone()
                } else {
                    bigint_literal(name, &cd.value)?
                }
            }
            v2::PrimitiveType::Float => float_literal(&cd.value),
            v2::PrimitiveType::Boolean => bool_literal(&cd.value).to_string(),
            v2::PrimitiveType::String => format!("{} as const", ts_string(&cd.value)),
            v2::PrimitiveType::Bytes | v2::PrimitiveType::Unspecified => return Ok(None),
        }
    } else {
        // An unresolved constant type, or a cross-package one whose package
        // the model does not hold: the backing is unknown here, so the
        // constant is skipped rather than mis-typed.
        return Ok(None);
    };

    Ok(Some(format!("{doc}{export}const {name} = {value};\n")))
}

fn emit_struct(ctx: &Ctx, decl: &v2::Decl, sd: &v2::StructDef) -> Result<String, GenerateError> {
    let doc = jsdoc(ctx, "", &ctx.decl_parts(decl), &[]);
    let export = export_kw(decl.visibility);
    let name = &decl.name;

    let mut props = String::new();
    for member in &sd.members {
        match &member.member {
            Some(v2::struct_member::Member::Field(field)) => {
                props.push_str(&emit_field(ctx, decl, field)?);
            }
            // A reserved tombstone occupies an ordinal but emits no property
            // (typl §7.4).
            Some(v2::struct_member::Member::Reserved(_)) | None => {}
        }
    }

    if props.is_empty() {
        Ok(format!("{doc}{export}interface {name} {{}}\n"))
    } else {
        Ok(format!("{doc}{export}interface {name} {{\n{props}}}\n"))
    }
}

fn emit_field(ctx: &Ctx, decl: &v2::Decl, field: &v2::Field) -> Result<String, GenerateError> {
    let mut tags = Vec::new();
    if let Some(v2::field_type::Kind::InlineScalar(td)) =
        field.r#type.as_ref().and_then(|ft| ft.kind.as_ref())
    {
        if let Some(unit) = unit_tag(td) {
            tags.push(unit);
        }
        if let Some(range) = td.constraint.as_ref().and_then(range_tag) {
            tags.push(range);
        }
    }
    if let Some(bounds) = field
        .r#type
        .as_ref()
        .and_then(|ft| ft.kind.as_ref())
        .and_then(bounds_tag)
    {
        tags.push(bounds);
    }

    let doc = jsdoc(ctx, "  ", &ctx.field_parts(decl, field), &tags);
    let (optional, ty) = match field.r#type.as_ref() {
        // The property form `name?: T` carries the absence, so the top-level
        // optional flag is peeled here rather than rendered `T | undefined`.
        Some(ft) => (ft.optional, kind_ts(ctx, ft.kind.as_ref())?),
        None => (false, "unknown".to_string()),
    };
    let marker = if optional { "?" } else { "" };
    Ok(format!("{doc}  {name}{marker}: {ty};\n", name = field.name))
}

/// An enum becomes a TypeScript `enum` with the declared discriminants
/// (typl §8). Variant names keep their typl `SCREAMING_SNAKE` spelling.
fn emit_enum(ctx: &Ctx, decl: &v2::Decl, ed: &v2::EnumDef) -> Result<String, GenerateError> {
    let doc = jsdoc(ctx, "", &ctx.decl_parts(decl), &[]);
    let export = export_kw(decl.visibility);
    let name = &decl.name;

    let mut members = String::new();
    for value in &ed.values {
        if value.value.unsigned_abs() > MAX_SAFE_INTEGER {
            return Err(GenerateError::Unrepresentable(format!(
                "enum {name} value {member} = {value} exceeds Number.MAX_SAFE_INTEGER; \
                 TypeScript enums are number-valued",
                member = value.name,
                value = value.value
            )));
        }
        members.push_str(&jsdoc(ctx, "  ", &ctx.value_parts(decl, &value.name), &[]));
        members.push_str(&format!(
            "  {member} = {value},\n",
            member = value.name,
            value = value.value
        ));
    }

    let declaration = if members.is_empty() {
        format!("{doc}{export}enum {name} {{}}\n")
    } else {
        format!("{doc}{export}enum {name} {{\n{members}}}\n")
    };
    if !ed.open {
        return Ok(declaration);
    }
    // An open enum keeps its `enum` and adds the type of a value that may be
    // outside it. A caller who writes `{ unknown: n }` for a declared `n` is
    // not stopped: the encoder writes `n`, which decodes as the member.
    Ok(format!(
        "{declaration}\n\
         /**\n \
         * A `{name}`, or a value that the enum does not declare.\n \
         *\n \
         * The codec decodes a declared value to the enum member and any other value to\n \
         * `{{ unknown: n }}`, and it encodes `{{ unknown: n }}` as `n`. A value\n \
         * `{{ unknown: n }}` whose `n` is declared is encoded as `n` and decodes as the\n \
         * member.\n \
         */\n\
         {export}type {name}Value = {name} | {{ readonly unknown: number }};\n"
    ))
}

/// An enum set becomes a branded scalar plus a `<Name>Bits` const object
/// holding the computed masks (typl §9). Narrow widths brand `number` and
/// admit bits 0..=31 (JS number bitwise operators truncate to 32 bits);
/// U64/I64 widths brand `bigint` and admit bits 0..=63.
fn emit_enum_set(
    ctx: &Ctx,
    decl: &v2::Decl,
    esd: &v2::EnumSetDef,
) -> Result<String, GenerateError> {
    let doc = jsdoc(ctx, "", &ctx.decl_parts(decl), &[]);
    let export = export_kw(decl.visibility);
    let name = &decl.name;
    let wide = matches!(
        v2::IntWidth::try_from(esd.width),
        Ok(v2::IntWidth::U64 | v2::IntWidth::I64)
    );
    let (base, max_bit, suffix) = if wide {
        ("bigint", 63, "n")
    } else {
        ("number", 31, "")
    };

    let mut bits = String::new();
    let mut declared_mask = 0u128;
    for bit in &esd.bits {
        if bit.value < 0 || bit.value > max_bit {
            return Err(GenerateError::Unrepresentable(format!(
                "enumset {name} bit {member} = {value} does not fit the {base}-branded \
                 form (bits 0..={max_bit})",
                member = bit.name,
                value = bit.value
            )));
        }
        let mask = 1u128 << bit.value;
        declared_mask |= mask;
        bits.push_str(&jsdoc(ctx, "  ", &ctx.value_parts(decl, &bit.name), &[]));
        bits.push_str(&format!("  {member}: {mask}{suffix},\n", member = bit.name));
    }

    if esd.open {
        // The bitwise operators of a number work on 32 signed bits, and a
        // bigint has unbounded sign extension, so the result is wrapped to
        // the width of the set.
        let kept = format!("value & ~{declared_mask}{suffix}");
        let expr = match v2::IntWidth::try_from(esd.width) {
            Ok(v2::IntWidth::U8 | v2::IntWidth::U16 | v2::IntWidth::U32) => {
                format!("(({kept}) >>> 0)")
            }
            Ok(v2::IntWidth::U64) => format!("globalThis.BigInt.asUintN(64, {kept})"),
            Ok(v2::IntWidth::I64) => format!("globalThis.BigInt.asIntN(64, {kept})"),
            _ => format!("({kept})"),
        };
        bits.push_str(&format!(
            "  /** The bits of `value` that no bit of this set declares. */\n  \
             unknownBits(value: {name}): {name} {{\n    return {expr} as {name};\n  }},\n"
        ));
    }

    let brand = ts_string(&format!("{}.{}", ctx.package, decl.name));
    Ok(format!(
        "{doc}{export}type {name} = {base} & {{ readonly __ridl: {brand} }};\n\
         \n\
         {export}const {name}Bits = {{\n{bits}}} as const;\n"
    ))
}

/// A union becomes a discriminated union type: one `{ kind; value }` member
/// per arm, the arm name as the `kind` literal (typl §10). Reserved arms
/// occupy an ordinal but emit no member.
fn emit_union(ctx: &Ctx, decl: &v2::Decl, ud: &v2::UnionDef) -> String {
    let doc = jsdoc(ctx, "", &ctx.decl_parts(decl), &[]);
    let export = export_kw(decl.visibility);
    let name = &decl.name;

    if ud.arms.is_empty() {
        return format!("{doc}{export}type {name} = never;\n");
    }

    let mut members = String::new();
    for arm in &ud.arms {
        members.push_str(&jsdoc(ctx, "  ", &ctx.arm_parts(decl, &arm.name), &[]));
        members.push_str(&format!(
            "  | {{ kind: {kind}; value: {ty} }}\n",
            kind = ts_string(&arm.name),
            ty = ctx.type_ref(&arm.type_ref)
        ));
    }
    // The last member line carries the terminating semicolon.
    let members = members.trim_end_matches('\n');
    format!("{doc}{export}type {name} =\n{members};\n")
}

// ---------------------------------------------------------------------------
// Type mapping.
// ---------------------------------------------------------------------------

/// The TypeScript type of a field-type kind. `None` (an absent kind) maps to
/// `unknown` — total, and honest about the missing information.
fn kind_ts(ctx: &Ctx, kind: Option<&v2::field_type::Kind>) -> Result<String, GenerateError> {
    let Some(kind) = kind else {
        return Ok("unknown".to_string());
    };
    match kind {
        v2::field_type::Kind::Named(name) => Ok(ctx.type_ref(name)),
        v2::field_type::Kind::Primitive(prim) => Ok(primitive_ts(*prim).to_string()),
        v2::field_type::Kind::InlineScalar(td) => Ok(scalar_base(td).to_string()),
        v2::field_type::Kind::Tuple(tuple) => tuple_type_ts(ctx, tuple),
        v2::field_type::Kind::Array(array) => {
            let element = match array.element.as_deref() {
                Some(element) => field_type_ts(ctx, element)?,
                None => "unknown".to_string(),
            };
            Ok(format!("readonly {}[]", parenthesized(element)))
        }
        v2::field_type::Kind::Map(map) => {
            let key = match map.key.as_deref() {
                Some(key) => field_type_ts(ctx, key)?,
                None => "unknown".to_string(),
            };
            let value = match map.value.as_deref() {
                Some(value) => field_type_ts(ctx, value)?,
                None => "unknown".to_string(),
            };
            Ok(format!(
                "globalThis.ReadonlyArray<readonly [{key}, {value}]>"
            ))
        }
        // The stream container is a ridl interaction shape (ridl §12); it has
        // no typl-surface position, so meeting one here is an IR
        // inconsistency, not a mapping gap to guess around.
        v2::field_type::Kind::Stream(_) => Err(GenerateError::Unrepresentable(
            "a stream type has no typl-surface representation; streams belong to \
             interaction parameters and returns (ridl §12)"
                .to_string(),
        )),
    }
}

/// The TypeScript type of a nested field type (array element, map key or
/// value): the optional flag renders as `| undefined` — the property form
/// `?:` only exists on struct and tuple fields.
fn field_type_ts(ctx: &Ctx, ft: &v2::FieldType) -> Result<String, GenerateError> {
    let inner = kind_ts(ctx, ft.kind.as_ref())?;
    if ft.optional {
        Ok(format!("{inner} | undefined"))
    } else {
        Ok(inner)
    }
}

/// An anonymous tuple becomes an inline object type with the named fields
/// (typl §11): `{ min: Speed; max: Speed }`.
fn tuple_type_ts(ctx: &Ctx, tuple: &v2::TupleType) -> Result<String, GenerateError> {
    if tuple.fields.is_empty() {
        return Ok("{}".to_string());
    }
    let mut fields = Vec::with_capacity(tuple.fields.len());
    for field in &tuple.fields {
        let (optional, ty) = match field.r#type.as_ref() {
            Some(ft) => (ft.optional, kind_ts(ctx, ft.kind.as_ref())?),
            None => (false, "unknown".to_string()),
        };
        let marker = if optional { "?" } else { "" };
        fields.push(format!("{}{marker}: {ty}", field.name));
    }
    Ok(format!("{{ {} }}", fields.join("; ")))
}

/// Wraps an array element type in parentheses when the unparenthesized form
/// would misparse (`readonly (readonly T[])[]`) or mis-bind
/// (`(T | undefined)[]`). Extra parentheses on an inline object type that
/// happens to contain `|` in a nested position are harmless.
fn parenthesized(element: String) -> String {
    if element.starts_with("readonly ") || element.contains(" | ") {
        format!("({element})")
    } else {
        element
    }
}

/// The brand base of a named or inline scalar (Appendix D language layer):
/// float backs to `number` (a JS number is an IEEE 754 double), integers to
/// `number` except the U64/I64 widths, whose values may exceed 2^53 and
/// therefore back to `bigint`.
fn scalar_base(td: &v2::TypeDef) -> &'static str {
    match backing_scalar(td) {
        ScalarBacking::Float => "number",
        ScalarBacking::Integer if is_wide(td) => "bigint",
        ScalarBacking::Integer => "number",
        ScalarBacking::Boolean => "boolean",
        ScalarBacking::String => "string",
        ScalarBacking::Bytes => "globalThis.Uint8Array",
    }
}

/// A bare primitive in field position (typl §15.3, map keys §12.2). The
/// unconstrained `integer` carries no width, so nothing proves its values
/// fit 2^53 — it maps to `bigint`, the widest exact integer TypeScript has.
fn primitive_ts(prim: i32) -> &'static str {
    match v2::PrimitiveType::try_from(prim).unwrap_or(v2::PrimitiveType::Unspecified) {
        v2::PrimitiveType::Boolean => "boolean",
        v2::PrimitiveType::Integer => "bigint",
        v2::PrimitiveType::Float => "number",
        v2::PrimitiveType::String => "string",
        v2::PrimitiveType::Bytes => "globalThis.Uint8Array",
        v2::PrimitiveType::Unspecified => "unknown",
    }
}

/// True when the type's derived width is one of the 64-bit integer widths —
/// the bigint-branding rule (exactness beyond 2^53).
fn is_wide(td: &v2::TypeDef) -> bool {
    matches!(
        td.width,
        Some(v2::type_def::Width::IntWidth(w))
            if matches!(v2::IntWidth::try_from(w), Ok(v2::IntWidth::U64 | v2::IntWidth::I64))
    )
}

/// Strips a regex literal's surrounding `/…/` delimiters, leaving the
/// pattern body. A value without both delimiters is returned unchanged.
fn strip_regex_delimiters(regex: &str) -> &str {
    regex
        .strip_prefix('/')
        .and_then(|rest| rest.strip_suffix('/'))
        .unwrap_or(regex)
}

// ---------------------------------------------------------------------------
// Scalar backing classification (shared by emission and init derivation).
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum ScalarBacking {
    Float,
    Integer,
    Boolean,
    String,
    Bytes,
}

/// The scalar class of a type definition's backing. A unit backing implies
/// float (typl §5.1).
fn backing_scalar(td: &v2::TypeDef) -> ScalarBacking {
    match td.backing.as_ref().and_then(|b| b.kind.as_ref()) {
        Some(v2::backing::Kind::Unit(_)) => ScalarBacking::Float,
        Some(v2::backing::Kind::Primitive(prim)) => {
            match v2::PrimitiveType::try_from(*prim).unwrap_or(v2::PrimitiveType::Unspecified) {
                v2::PrimitiveType::Boolean => ScalarBacking::Boolean,
                v2::PrimitiveType::Integer => ScalarBacking::Integer,
                v2::PrimitiveType::Float => ScalarBacking::Float,
                v2::PrimitiveType::String => ScalarBacking::String,
                v2::PrimitiveType::Bytes | v2::PrimitiveType::Unspecified => ScalarBacking::Bytes,
            }
        }
        None => ScalarBacking::Float,
    }
}

/// The backing class and 64-bit-width flag of a same-package named scalar
/// type, or `None` when the reference does not name a scalar `TypeDef` in
/// this package.
fn same_package_scalar_backing(ctx: &Ctx, reference: &str) -> Option<(ScalarBacking, bool)> {
    match &ctx.lookup(reference)?.kind {
        Some(v2::decl::Kind::TypeDef(td)) => Some((backing_scalar(td), is_wide(td))),
        _ => None,
    }
}

/// The backing class and 64-bit-width flag of a named scalar type, or `None`
/// when the reference does not name a scalar. A bare reference is read from
/// this package's declarations, and a `pkg.Name` reference from the
/// declarations of that package in the model, which holds it only when the
/// package was given to the lowering.
fn scalar_backing_of(ctx: &Ctx, reference: &str) -> Option<(ScalarBacking, bool)> {
    if let Some(found) = same_package_scalar_backing(ctx, reference) {
        return Some(found);
    }
    let (package, name) = reference.rsplit_once('.')?;
    let scalar = ctx.model.foreign.iter().find_map(|foreign| {
        let declaration = foreign.declaration.as_ref()?;
        if foreign.package != package || declared(declaration.name.as_ref()) != name {
            return None;
        }
        match &declaration.kind {
            Some(v1::declaration::Kind::Scalar(scalar)) => Some(scalar),
            _ => None,
        }
    })?;
    let backing = match scalar.class() {
        v1::ScalarClass::Integer => ScalarBacking::Integer,
        v1::ScalarClass::Boolean => ScalarBacking::Boolean,
        v1::ScalarClass::String => ScalarBacking::String,
        v1::ScalarClass::Bytes | v1::ScalarClass::Unspecified => ScalarBacking::Bytes,
        v1::ScalarClass::Float => ScalarBacking::Float,
    };
    let wide = matches!(
        scalar.width,
        Some(v1::scalar::Width::IntWidth(w))
            if matches!(v1::IntWidth::try_from(w), Ok(v1::IntWidth::U64 | v1::IntWidth::I64))
    );
    Some((backing, wide))
}

/// Maps a typl primitive keyword written as a type reference to its
/// primitive.
fn primitive_keyword(reference: &str) -> Option<v2::PrimitiveType> {
    match reference {
        "boolean" => Some(v2::PrimitiveType::Boolean),
        "integer" => Some(v2::PrimitiveType::Integer),
        "float" => Some(v2::PrimitiveType::Float),
        "string" => Some(v2::PrimitiveType::String),
        "bytes" => Some(v2::PrimitiveType::Bytes),
        _ => None,
    }
}

// ---------------------------------------------------------------------------
// Init-function derivation — the leaf-recursion rule (typl §5.8), mirroring
// crates/ridl-backend-rust/src/defaults.rs.
// ---------------------------------------------------------------------------

/// The complete `function init<Name>()` block for a declaration, or `None`
/// when the type is not fully init-constructible.
fn init_function(ctx: &Ctx, decl: &v2::Decl) -> Option<String> {
    let expr = decl_init_expr(ctx, decl)?;
    let export = export_kw(decl.visibility);
    let name = &decl.name;
    // The init of an open enum can be `{ unknown: 0 }`, which is not a member.
    let ty = ctx.type_ref(name);
    Some(format!(
        "{export}function init{name}(): {ty} {{\n  return {expr};\n}}\n"
    ))
}

/// The names of the declarations of `package` for which `<base>.ts` exports an
/// `init<Name>` function: the ones [`init_function`] writes.
pub(crate) fn init_function_names(package: &v2::Package, model: &v1::Model) -> BTreeSet<String> {
    let ctx = Ctx::new(package, model, Output::default());
    package
        .decls
        .iter()
        .filter(|decl| decl.visibility != v2::Visibility::Internal as i32)
        .filter(|decl| init_function(&ctx, decl).is_some())
        .map(|decl| decl.name.clone())
        .collect()
}

/// The expression behind `return` for a top-level declaration's init
/// function, or `None` when the declaration is not init-constructible.
fn decl_init_expr(ctx: &Ctx, decl: &v2::Decl) -> Option<String> {
    match &decl.kind {
        Some(v2::decl::Kind::TypeDef(td)) => type_def_init(&decl.name, td),
        Some(v2::decl::Kind::StructDef(sd)) => struct_init(ctx, sd),
        Some(v2::decl::Kind::EnumDef(ed)) => enum_init(&decl.name, ed),
        Some(v2::decl::Kind::EnumSetDef(esd)) => Some(enum_set_init(&decl.name, esd)),
        Some(v2::decl::Kind::UnionDef(ud)) => union_init(ctx, ud),
        _ => None,
    }
}

/// Reference position: what is known about the slot a value fills. `flag` is
/// the enclosing field's derivability flag (`Some` for a struct field,
/// `None` for a tuple field or a collection element, which carry no
/// `InitValue`).
struct Slot<'a> {
    init_value: Option<&'a str>,
    declared_init: Option<&'a str>,
    flag: Option<bool>,
}

impl Slot<'_> {
    const BARE: Slot<'static> = Slot {
        init_value: None,
        declared_init: None,
        flag: None,
    };
}

fn type_def_init(name: &str, td: &v2::TypeDef) -> Option<String> {
    let init = td.init.as_ref()?;
    if !init.derivable {
        return None;
    }
    let value = scalar_init_value(backing_scalar(td), is_wide(td), init.value.as_deref())?;
    Some(format!("{value} as {name}"))
}

/// The unbranded init value for a scalar backing. A derivable numeric or
/// unit type carries its init text (`"0"` or `min`). A string type with a
/// declared init emits that init verbatim; without one the derivable case
/// admits length 0 and defaults to the empty string (I1). A bytes type with
/// a declared init has no faithful literal form here, so it gets no init
/// rather than a wrong (empty) one; the derivable zero-length case defaults
/// to the empty `Uint8Array`. A 64-bit integer whose init text is not a
/// plain integer has no bigint literal form and gets no init.
fn scalar_init_value(backing: ScalarBacking, wide: bool, value: Option<&str>) -> Option<String> {
    match backing {
        ScalarBacking::Float => Some(float_literal(value?)),
        ScalarBacking::Integer if wide => {
            let value = value?;
            is_integer_form(value).then(|| format!("{value}n"))
        }
        ScalarBacking::Integer => {
            // Defense in depth: a value past 2^53 under a narrow width would
            // round as a `number` literal, so the init is denied instead.
            let value = value?;
            fits_safe_number(value).then(|| value.to_string())
        }
        ScalarBacking::Boolean => Some(bool_literal(value.unwrap_or("false")).to_string()),
        ScalarBacking::String => match value {
            Some(text) if !text.is_empty() => Some(ts_string(text)),
            _ => Some("''".to_string()),
        },
        ScalarBacking::Bytes => match value {
            Some(text) if !text.is_empty() => None,
            _ => Some("new globalThis.Uint8Array(0)".to_string()),
        },
    }
}

/// The init object literal for a struct: one property per derivable field,
/// optional fields omitted (absence is the typl `?` init, typl §7.1).
fn struct_init(ctx: &Ctx, sd: &v2::StructDef) -> Option<String> {
    let mut props = Vec::new();
    for member in &sd.members {
        if let Some(v2::struct_member::Member::Field(field)) = &member.member {
            let ft = field.r#type.as_ref()?;
            if ft.optional {
                continue;
            }
            let init = field.init.as_ref();
            let slot = Slot {
                init_value: init.and_then(|i| i.value.as_deref()),
                declared_init: field.declared_init.as_deref(),
                flag: Some(init.map(|i| i.derivable).unwrap_or(false)),
            };
            let expr = slot_init(ctx, ft, &slot)?;
            props.push(format!("    {}: {expr},\n", field.name));
        }
    }
    if props.is_empty() {
        return Some("{}".to_string());
    }
    Some(format!("{{\n{}  }}", props.concat()))
}

fn slot_init(ctx: &Ctx, ft: &v2::FieldType, slot: &Slot) -> Option<String> {
    if ft.optional {
        // Only reachable in nested positions (struct and tuple fields omit
        // the property instead); absence renders as `undefined`.
        return Some("globalThis.undefined".to_string());
    }
    match &ft.kind {
        Some(v2::field_type::Kind::Named(reference)) => named_init(ctx, reference, slot),
        Some(v2::field_type::Kind::Primitive(prim)) => primitive_init(*prim, slot),
        Some(v2::field_type::Kind::InlineScalar(td)) => {
            if slot.flag == Some(false) {
                None
            } else {
                scalar_init_value(backing_scalar(td), is_wide(td), slot.init_value)
            }
        }
        Some(v2::field_type::Kind::Tuple(tuple)) => tuple_init(ctx, tuple),
        Some(v2::field_type::Kind::Array(array)) => array_init(ctx, array, slot),
        Some(v2::field_type::Kind::Map(map)) => map_init(ctx, map, slot),
        Some(v2::field_type::Kind::Stream(_)) | None => None,
    }
}

fn named_init(ctx: &Ctx, reference: &str, slot: &Slot) -> Option<String> {
    if let Some((package, name)) = reference.rsplit_once('.') {
        // Cross-package: the remote backing is not resolvable here. A
        // declared init on such a field cannot be faithfully cast without
        // that backing, so the containing type gets no init at all (I2).
        // Without a declared init, trust the enclosing field's flag and call
        // the referenced package's generated init function.
        if slot.declared_init.is_some() {
            None
        } else if slot.flag == Some(true) {
            Some(ctx.cross_package_init_call(package, name))
        } else {
            None
        }
    } else if let Some(decl) = ctx.lookup(reference) {
        match &decl.kind {
            Some(v2::decl::Kind::TypeDef(td)) => {
                type_def_init(reference, td)?;
                if let Some(declared) = slot.declared_init {
                    let value = scalar_init_value(backing_scalar(td), is_wide(td), Some(declared))?;
                    Some(format!("{value} as {reference}"))
                } else {
                    Some(format!("init{reference}()"))
                }
            }
            // Same-package composite, enum, or enum set: recurse rather than
            // trust a one-level flag.
            _ => named_same_package_init(ctx, reference),
        }
    } else {
        None
    }
}

fn named_same_package_init(ctx: &Ctx, reference: &str) -> Option<String> {
    let decl = ctx.lookup(reference)?;
    // Guard the one recursion point into a same-package declaration's init.
    // A cyclic composite (`struct S { next: S }`) is TYPL-206 upstream, but
    // the backend must not trust that gate: on a cycle it denies an init
    // rather than recurse forever and overflow the stack (C1b).
    if !ctx.enter_init(reference) {
        return None;
    }
    let derivable = decl_init_expr(ctx, decl).is_some();
    ctx.leave_init(reference);
    derivable.then(|| format!("init{reference}()"))
}

fn primitive_init(prim: i32, slot: &Slot) -> Option<String> {
    match v2::PrimitiveType::try_from(prim).unwrap_or(v2::PrimitiveType::Unspecified) {
        // The bare `integer` maps to `bigint` (no width), so its init is an
        // `n`-suffixed literal.
        v2::PrimitiveType::Integer => {
            let value = slot.init_value.unwrap_or("0");
            is_integer_form(value).then(|| format!("{value}n"))
        }
        v2::PrimitiveType::Float => Some(float_literal(slot.init_value.unwrap_or("0"))),
        v2::PrimitiveType::Boolean => {
            Some(bool_literal(slot.init_value.unwrap_or("false")).to_string())
        }
        v2::PrimitiveType::String if slot.flag != Some(false) => Some("''".to_string()),
        v2::PrimitiveType::Bytes if slot.flag != Some(false) => {
            Some("new globalThis.Uint8Array(0)".to_string())
        }
        _ => None,
    }
}

/// The inline init object for a tuple (typl §11): tuple fields carry no
/// `InitValue`, so each slot is bare — a cross-package tuple field cannot be
/// resolved and makes the tuple non-constructible.
fn tuple_init(ctx: &Ctx, tuple: &v2::TupleType) -> Option<String> {
    if tuple.fields.is_empty() {
        return Some("{}".to_string());
    }
    let mut props = Vec::with_capacity(tuple.fields.len());
    for field in &tuple.fields {
        let ft = field.r#type.as_ref()?;
        if ft.optional {
            continue;
        }
        let expr = slot_init(ctx, ft, &Slot::BARE)?;
        props.push(format!("{}: {expr}", field.name));
    }
    Some(format!("{{ {} }}", props.join(", ")))
}

/// The init of an array slot: the min-bound count of element inits
/// (typl §5.8) — `[]` when the minimum is zero.
fn array_init(ctx: &Ctx, array: &v2::ArrayType, slot: &Slot) -> Option<String> {
    // A fixed array has min == max, so `min` is the count in both the fixed
    // and the bounded form.
    let count = array.min;
    if count == 0 {
        return Some("[]".to_string());
    }
    let element_slot = Slot {
        init_value: None,
        declared_init: None,
        flag: slot.flag,
    };
    let element = slot_init(ctx, array.element.as_deref()?, &element_slot)?;
    Some(array_from(count, &element))
}

/// The init of a map slot: the min-bound count of entry inits (typl §5.8) —
/// `[]` when the minimum is zero.
fn map_init(ctx: &Ctx, map: &v2::MapType, slot: &Slot) -> Option<String> {
    if map.min == 0 {
        return Some("[]".to_string());
    }
    let entry_slot = Slot {
        init_value: None,
        declared_init: None,
        flag: slot.flag,
    };
    let key = slot_init(ctx, map.key.as_deref()?, &entry_slot)?;
    let value = slot_init(ctx, map.value.as_deref()?, &entry_slot)?;
    Some(array_from(map.min, &format!("[{key}, {value}] as const")))
}

/// `Array.from({ length: n }, () => body)` — the one place this backend emits
/// an arrow function **expression**, so the rule below cannot be missed by a
/// later call site. The backend emits no arrow types.
///
/// A concise arrow body that starts with `{` is parsed as a **block**, not as
/// an object literal: `() => { first: x }` is a block holding a labelled
/// statement, so the callback returns `undefined`, and `() => { first: x,
/// latest: y }` is a syntax error. Such a body is parenthesised (issue #177).
///
/// Of the init forms [`slot_init`] produces, only [`tuple_init`] renders as an
/// object literal, so today the array element form is the one that reaches the
/// rule — an array whose element is a tuple. The map entry form renders
/// `[k, v] as const` and is left unchanged. The check is on the emitted text
/// rather than on the element kind, so a later init form that renders as an
/// object literal is covered by construction.
fn array_from(count: u64, body: &str) -> String {
    let body = if body.starts_with('{') {
        format!("({body})")
    } else {
        body.to_string()
    };
    format!("globalThis.Array.from({{ length: {count} }}, () => {body})")
}

fn enum_init(name: &str, ed: &v2::EnumDef) -> Option<String> {
    // The value 0 if declared, else the lowest declared value (typl §5.8).
    // An open enum with no declared value has only `{ unknown: 0 }`.
    let chosen = ed
        .values
        .iter()
        .find(|value| value.value == 0)
        .or_else(|| ed.values.iter().min_by_key(|value| value.value));
    let Some(chosen) = chosen else {
        return ed.open.then(|| "{ unknown: 0 }".to_string());
    };
    Some(format!("{name}.{}", chosen.name))
}

fn enum_set_init(name: &str, esd: &v2::EnumSetDef) -> String {
    // The empty set — no bits set (typl §5.8, §9).
    let wide = matches!(
        v2::IntWidth::try_from(esd.width),
        Ok(v2::IntWidth::U64 | v2::IntWidth::I64)
    );
    let zero = if wide { "0n" } else { "0" };
    format!("{zero} as {name}")
}

fn union_init(ctx: &Ctx, ud: &v2::UnionDef) -> Option<String> {
    // The first arm's init (typl §5.8). The arm references a named type.
    let first = ud.arms.first()?;
    let value = if first.type_ref.contains('.') {
        None
    } else {
        named_same_package_init(ctx, &first.type_ref)
    }?;
    Some(format!(
        "{{ kind: {kind}, value: {value} }}",
        kind = ts_string(&first.name)
    ))
}

// ---------------------------------------------------------------------------
// Attributes: docs, deprecation, visibility.
// ---------------------------------------------------------------------------

/// The doc fields of one carrier in the model. A carrier the model does not
/// hold has no doc, which [`TsDocParts::EMPTY`] states.
struct TsDocParts<'a> {
    doc: &'a str,
    links: &'a [v1::DocLink],
    see: &'a [v1::DocLink],
    since: &'a [String],
    rules: &'a [v1::Rule],
    /// The deprecation reason; `Some("")` is a deprecation with no reason.
    deprecated: Option<&'a str>,
}

impl<'a> TsDocParts<'a> {
    const EMPTY: TsDocParts<'static> = TsDocParts {
        doc: "",
        links: &[],
        see: &[],
        since: &[],
        rules: &[],
        deprecated: None,
    };

    fn declaration(decl: &'a v1::Declaration) -> Self {
        TsDocParts {
            doc: &decl.doc,
            links: &decl.links,
            see: &decl.see,
            since: &decl.since,
            rules: &decl.rules,
            deprecated: decl.deprecated.as_deref(),
        }
    }

    fn field(field: &'a v1::Field) -> Self {
        TsDocParts {
            doc: &field.doc,
            links: &field.links,
            see: &field.see,
            since: &field.since,
            rules: &field.rules,
            deprecated: field.deprecated.as_deref(),
        }
    }

    fn enum_value(value: &'a v1::EnumValue) -> Self {
        TsDocParts {
            doc: &value.doc,
            links: &value.links,
            see: &value.see,
            since: &value.since,
            rules: &value.rules,
            deprecated: None,
        }
    }

    fn arm(arm: &'a v1::Arm) -> Self {
        TsDocParts {
            doc: &arm.doc,
            links: &arm.links,
            see: &arm.see,
            since: &arm.since,
            rules: &arm.rules,
            deprecated: None,
        }
    }
}

impl<'a> Ctx<'a> {
    /// The model's declaration for `decl`.
    fn documented(&self, decl: &v2::Decl) -> Option<&'a v1::Declaration> {
        self.documented.get(decl.name.as_str()).copied()
    }

    fn decl_parts(&self, decl: &v2::Decl) -> TsDocParts<'a> {
        self.documented(decl)
            .map(TsDocParts::declaration)
            .unwrap_or(TsDocParts::EMPTY)
    }

    /// The doc fields of the field `field` of the struct `decl`.
    fn field_parts(&self, decl: &v2::Decl, field: &v2::Field) -> TsDocParts<'a> {
        let Some(v1::declaration::Kind::Struct(st)) =
            self.documented(decl).and_then(|decl| decl.kind.as_ref())
        else {
            return TsDocParts::EMPTY;
        };
        st.slots
            .iter()
            .find_map(|slot| match slot.occupant.as_ref() {
                Some(v1::slot::Occupant::Field(found))
                    if declared(found.name.as_ref()) == field.name =>
                {
                    Some(TsDocParts::field(found))
                }
                _ => None,
            })
            .unwrap_or(TsDocParts::EMPTY)
    }

    /// The doc fields of the value `name` of the enum or the enum set `decl`.
    fn value_parts(&self, decl: &v2::Decl, name: &str) -> TsDocParts<'a> {
        let values = match self.documented(decl).and_then(|decl| decl.kind.as_ref()) {
            Some(v1::declaration::Kind::Enum(en)) => &en.values,
            Some(v1::declaration::Kind::EnumSet(set)) => &set.bits,
            _ => return TsDocParts::EMPTY,
        };
        values
            .iter()
            .find(|value| declared(value.name.as_ref()) == name)
            .map(TsDocParts::enum_value)
            .unwrap_or(TsDocParts::EMPTY)
    }

    /// The doc fields of the arm `name` of the union `decl`.
    fn arm_parts(&self, decl: &v2::Decl, name: &str) -> TsDocParts<'a> {
        let Some(v1::declaration::Kind::Union(union)) =
            self.documented(decl).and_then(|decl| decl.kind.as_ref())
        else {
            return TsDocParts::EMPTY;
        };
        union
            .arms
            .iter()
            .find(|arm| declared(arm.name.as_ref()) == name)
            .map(TsDocParts::arm)
            .unwrap_or(TsDocParts::EMPTY)
    }
}

/// The declared spelling of a model name.
fn declared(name: Option<&v1::Spellings>) -> &str {
    name.map(|name| name.declared.as_str()).unwrap_or_default()
}

/// A TSDoc block, indented by `indent`; empty when there is nothing to say.
/// The parts, in order, each omitted when empty:
///
/// 1. the doc, with each link replaced (see [`linked`]);
/// 2. `@remarks`, `Rules:`, then one `- <text>` line per rule, the text
///    verbatim, after a blank line when the doc precedes it;
/// 3. after a blank line when anything precedes them, the block tags: `tags`
///    (`@unit`, `@range`, `@bounds`), one `@see` per `see` target, one
///    `@since` per version, and `@deprecated`.
///
/// Every line goes through the same escape of `*/`, which would otherwise
/// close the comment.
fn jsdoc(ctx: &Ctx, indent: &str, parts: &TsDocParts<'_>, tags: &[String]) -> String {
    let mut body: Vec<String> = Vec::new();
    if !parts.doc.is_empty() {
        body.push(linked(ctx, parts.doc, parts.links));
    }
    if !parts.rules.is_empty() {
        if !body.is_empty() {
            body.push(String::new());
        }
        body.push("@remarks".to_string());
        body.push("Rules:".to_string());
        body.extend(parts.rules.iter().map(|rule| format!("- {}", rule.text)));
    }
    let mut block_tags: Vec<String> = tags.to_vec();
    block_tags.extend(
        parts
            .see
            .iter()
            .map(|see| format!("@see {}", rendered_link(ctx, see))),
    );
    block_tags.extend(
        parts
            .since
            .iter()
            .map(|version| format!("@since {version}")),
    );
    block_tags.extend(deprecated_tags(parts.deprecated));

    if body.is_empty() && block_tags.is_empty() {
        return String::new();
    }
    if !body.is_empty() && !block_tags.is_empty() {
        body.push(String::new());
    }
    body.extend(block_tags);

    let mut out = format!("{indent}/**\n");
    for line in body.iter().flat_map(|text| text.split('\n')) {
        let line = line.replace("*/", "*\\/");
        if line.is_empty() {
            out.push_str(&format!("{indent} *\n"));
        } else {
            out.push_str(&format!("{indent} * {line}\n"));
        }
    }
    out.push_str(&format!("{indent} */\n"));
    out
}

/// `doc` with the `len` bytes at each link's `offset` replaced by the link's
/// rendering, from the last link to the first, so that each earlier offset
/// stays valid. A link whose range is out of bounds, does not fall on a
/// character boundary, or overlaps a link already replaced leaves the text
/// unchanged rather than panicking.
fn linked(ctx: &Ctx, doc: &str, links: &[v1::DocLink]) -> String {
    let mut text = doc.to_string();
    let mut ordered: Vec<&v1::DocLink> = links.iter().collect();
    ordered.sort_by_key(|link| std::cmp::Reverse(link.offset));
    let mut limit = doc.len();
    for link in ordered {
        // A zero-length link has no text to replace, and at the offset of a
        // link already replaced it would insert a second rendering.
        if link.len == 0 {
            continue;
        }
        let start = link.offset as usize;
        let Some(end) = start.checked_add(link.len as usize) else {
            continue;
        };
        if end > limit || text.get(start..end).is_none() {
            continue;
        }
        text.replace_range(start..end, &rendered_link(ctx, link));
        limit = start;
    }
    text
}

/// `{@link <name>}` when the target is emitted or imported by this module,
/// using `ctx.local_doc_namespace` for a local declaration (`t.` for codec
/// stream methods). Otherwise a code span of the qualified target name.
fn rendered_link(ctx: &Ctx, link: &v1::DocLink) -> String {
    match ts_link(
        ctx.model,
        &ctx.output,
        &link.target,
        ctx.local_doc_namespace,
    ) {
        Some(name) => format!("{{@link {name}}}"),
        None => format!("`{}`", link.target),
    }
}

/// The TypeScript name a doc link's `target` resolves to, or `None` when the
/// target is not an item of this module: `target` is a canonical qualified
/// name `pkg.Name` with an optional `.member`.
///
/// `local_namespace` prefixes a local declaration: empty in the domain module,
/// `t.` in codec stream methods, which import the domain module as `t`.
///
/// - A declaration of the package is its prefixed name, when emitted.
/// - A foreign declaration is `<alias>.<Name>`, the alias of the namespace
///   import, when the module imports its package.
/// - A member is the declaration's name and the member's spelling: a struct
///   field's declared name, an enum value's declared name, and an enum set
///   bit under the `<Name>Bits` object that holds it. A union arm, and a
///   member of a scalar or a constant, has no TypeScript member.
/// - An `internal` declaration, an interface, an interaction, and anything
///   else, is `None`.
fn ts_link(
    model: &v1::Model,
    output: &Output,
    target: &str,
    local_namespace: &str,
) -> Option<String> {
    let package = model
        .scope
        .as_ref()
        .map(|scope| scope.package.as_str())
        .unwrap_or_default();
    let local = model.declarations.iter().map(|decl| (package, decl, None));
    let foreign = model.foreign.iter().filter_map(|foreign| {
        let alias = package_alias(&foreign.package);
        foreign
            .declaration
            .as_ref()
            .map(|decl| (foreign.package.as_str(), decl, Some(alias)))
    });
    for (owner, decl, alias) in local.chain(foreign) {
        let name = declared(decl.name.as_ref());
        let qualified = format!("{owner}.{name}");
        let Some(rest) = target.strip_prefix(qualified.as_str()) else {
            continue;
        };
        if !rest.is_empty() && !rest.starts_with('.') {
            continue;
        }
        if decl.visibility == v1::Visibility::Internal as i32 {
            return None;
        }
        let in_output = match &alias {
            Some(_) => output.imports.contains(owner) && foreign_module_emits(model, decl),
            None => output.emitted.contains(name),
        };
        if !in_output {
            return None;
        }
        let prefix = alias
            .map(|alias| format!("{alias}."))
            .unwrap_or_else(|| local_namespace.to_string());
        let Some(member) = rest.strip_prefix('.') else {
            return Some(format!("{prefix}{name}"));
        };
        return ts_member(decl, member).map(|member| format!("{prefix}{member}"));
    }
    None
}

/// Whether the module of the package `owner` emits its declaration `decl`,
/// by the rule `emit_const` applies: every kind but a constant is emitted,
/// and a constant is emitted when it is a regex, a primitive other than
/// `bytes`, or of a named scalar of any package that is not backed by
/// `bytes`. A named scalar this model does not hold gives `false`.
fn foreign_module_emits(model: &v1::Model, decl: &v1::Declaration) -> bool {
    let Some(v1::declaration::Kind::Constant(constant)) = decl.kind.as_ref() else {
        return true;
    };
    match constant.typed.as_ref() {
        Some(v1::constant::Typed::RegexBody(_)) => true,
        Some(v1::constant::Typed::Primitive(primitive)) => !matches!(
            v1::PrimitiveType::try_from(*primitive),
            Ok(v1::PrimitiveType::Bytes | v1::PrimitiveType::Unspecified) | Err(_)
        ),
        Some(v1::constant::Typed::Named(named)) => {
            if !named.resolved {
                return false;
            }
            let target = if named.foreign {
                model
                    .foreign
                    .get(named.index as usize)
                    .and_then(|foreign| foreign.declaration.as_ref())
            } else {
                model.declarations.get(named.index as usize)
            };
            matches!(
                target.and_then(|target| target.kind.as_ref()),
                Some(v1::declaration::Kind::Scalar(scalar))
                    if scalar.class != v1::ScalarClass::Bytes as i32
            )
        }
        Some(v1::constant::Typed::Unresolved(_)) | None => false,
    }
}

/// The TypeScript spelling of the member `member` (its declared name) of
/// `decl`, qualified by the item that holds it, or `None` when `decl` has no
/// such member in TypeScript.
fn ts_member(decl: &v1::Declaration, member: &str) -> Option<String> {
    use v1::declaration::Kind;
    let name = declared(decl.name.as_ref());
    let is = |spelled: Option<&v1::Spellings>| declared(spelled) == member;
    match decl.kind.as_ref()? {
        Kind::Struct(st) => st
            .slots
            .iter()
            .any(|slot| {
                matches!(
                    slot.occupant.as_ref(),
                    Some(v1::slot::Occupant::Field(field)) if is(field.name.as_ref())
                )
            })
            .then(|| format!("{name}.{member}")),
        Kind::Enum(en) => en
            .values
            .iter()
            .any(|value| is(value.name.as_ref()))
            .then(|| format!("{name}.{member}")),
        Kind::EnumSet(set) => set
            .bits
            .iter()
            .any(|bit| is(bit.name.as_ref()))
            .then(|| format!("{name}Bits.{member}")),
        Kind::Union(_) | Kind::Scalar(_) | Kind::Constant(_) => None,
    }
}

/// The structured JSDoc tags of a named scalar declaration: unit and range.
fn type_def_tags(td: &v2::TypeDef) -> Vec<String> {
    let mut tags = Vec::new();
    if let Some(unit) = unit_tag(td) {
        tags.push(unit);
    }
    if let Some(range) = td.constraint.as_ref().and_then(range_tag) {
        tags.push(range);
    }
    tags
}

fn unit_tag(td: &v2::TypeDef) -> Option<String> {
    match td.backing.as_ref().and_then(|b| b.kind.as_ref()) {
        Some(v2::backing::Kind::Unit(unit)) => Some(format!("@unit {unit}")),
        _ => None,
    }
}

/// `@range [min..max step s]` in the typl surface spelling; absent when the
/// constraint carries no numeric bounds.
fn range_tag(constraint: &v2::Constraint) -> Option<String> {
    if constraint.min.is_none() && constraint.max.is_none() && constraint.step.is_none() {
        return None;
    }
    let mut text = format!(
        "@range [{}..{}",
        constraint.min.as_deref().unwrap_or(""),
        constraint.max.as_deref().unwrap_or("")
    );
    if let Some(step) = &constraint.step {
        text.push_str(&format!(" step {step}"));
    }
    text.push(']');
    Some(text)
}

/// `@bounds N` for a fixed collection, `@bounds min..max` for a bounded one
/// — the array and map bounds of a field's top-level type (typl §12).
fn bounds_tag(kind: &v2::field_type::Kind) -> Option<String> {
    let (min, max) = match kind {
        v2::field_type::Kind::Array(array) => (array.min, array.max),
        v2::field_type::Kind::Map(map) => (map.min, map.max),
        _ => return None,
    };
    if min == max {
        Some(format!("@bounds {max}"))
    } else {
        Some(format!("@bounds {min}..{max}"))
    }
}

/// `@deprecated` maps to the JSDoc tag; a present-but-empty reason (the
/// IR's `Some("")`) still emits the bare tag (typl §14.2).
fn deprecated_tags(reason: Option<&str>) -> Vec<String> {
    match reason {
        Some("") => vec!["@deprecated".to_string()],
        Some(reason) => vec![format!("@deprecated {reason}")],
        None => Vec::new(),
    }
}

/// `internal` maps to a module-local (non-exported) declaration — the
/// TypeScript package-private mechanism (ADR-0002 §8, ADR-0008 decision 7,
/// typl §3.3). The rule is per declaration, not per module: a package holding
/// one `internal` and one public declaration emits one module-local shape and
/// one exported shape.
pub(crate) fn export_kw(visibility: i32) -> &'static str {
    match v2::Visibility::try_from(visibility).unwrap_or(v2::Visibility::Unspecified) {
        v2::Visibility::Internal => "",
        _ => "export ",
    }
}

// ---------------------------------------------------------------------------
// Literals.
// ---------------------------------------------------------------------------

/// A float literal from a canonical decimal string: a decimal point is added
/// to an integer-form value so the emitted literal reads as a float.
fn float_literal(value: &str) -> String {
    if !value.contains('.') && !value.contains('e') && !value.contains('E') {
        format!("{value}.0")
    } else {
        value.to_string()
    }
}

/// An `n`-suffixed bigint literal, or [`GenerateError::Unrepresentable`]
/// when the canonical value is not a plain integer.
fn bigint_literal(name: &str, value: &str) -> Result<String, GenerateError> {
    if is_integer_form(value) {
        Ok(format!("{value}n"))
    } else {
        Err(GenerateError::Unrepresentable(format!(
            "constant {name}: value {value:?} is not an integer, but its type is \
             bigint-branded (64-bit width)"
        )))
    }
}

/// True when `value` is a plain decimal integer (an optional leading minus
/// and digits) — the only form a bigint literal admits.
fn is_integer_form(value: &str) -> bool {
    let digits = value.strip_prefix('-').unwrap_or(value);
    !digits.is_empty() && digits.bytes().all(|b| b.is_ascii_digit())
}

/// True when the canonical integer value fits TypeScript's exact `number`
/// range (|v| <= 2^53 - 1) — the Appendix D footnote applied to a known
/// value.
fn fits_safe_number(value: &str) -> bool {
    value
        .parse::<i128>()
        .is_ok_and(|v| v.unsigned_abs() <= u128::from(MAX_SAFE_INTEGER))
}

fn bool_literal(value: &str) -> &'static str {
    if value == "true" { "true" } else { "false" }
}

/// A single-quoted TypeScript string literal with the JS escapes applied.
fn ts_string(text: &str) -> String {
    let mut out = String::with_capacity(text.len() + 2);
    out.push('\'');
    for ch in text.chars() {
        match ch {
            '\\' => out.push_str("\\\\"),
            '\'' => out.push_str("\\'"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            c if (c as u32) < 0x20 => out.push_str(&format!("\\u{:04x}", c as u32)),
            c => out.push(c),
        }
    }
    out.push('\'');
    out
}

mod codec;
mod contract;
mod instances;

pub use codec::{
    OtherPackage, codec_imports, generate_codec, generate_codec_with, has_codec_module,
};
pub use contract::Backend;
pub use instances::generate_instances_module;

#[cfg(test)]
mod tests;
