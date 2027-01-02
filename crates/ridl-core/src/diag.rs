//! The coded diagnostic model every compiler pass emits (ADR-0004 §5, ADR-0007 decision 2).
//!
//! A [`Diagnostic`] is a first-class homegrown value — a stable [`DiagCode`], a
//! [`Severity`], a message, a primary source [`Span`], secondary [`Label`]s, and
//! optional [`FixIt`]s — held as the single source of truth and accumulated in a
//! `Vec`, never modeled as an error return (ADR-0004 §5). The struct maps two
//! ways: to a terminal renderer for the CLI ([`render`](render::render), over
//! `codespan-reporting`) and, in a later epic, to LSP `Diagnostic` for editors.
//!
//! # Namespaces (ADR-0007 decision 2)
//!
//! Codes are grouped by hundreds and never renumbered or reused; a code
//! retired from the `RIDL-`, `TYPL-` or `RSDL-` catalogue is listed in
//! [`RETIRED_RIDL_CODES`], [`RETIRED_TYPL_CODES`] or [`RETIRED_RSDL_CODES`],
//! and a guard keeps it out; the lint name of a retired code is listed in
//! [`RETIRED_LINT_NAMES`] and is never given to another row.
//! Five namespaces are in play across the family, one catalogue each:
//!
//! - `FORM-…` — the shared family grammar: lexical `0xx`, parse `1xx`, and the
//!   general form §4.3 attribute rules. Named after the general form's own
//!   "shared form namespace". [`FORM_CATALOG`].
//! - `TYPL-…` — typl semantic rules, defined by the typl reference §16.
//!   [`TYPL_CATALOG`].
//! - `RIDL-…` — ridl interaction rules, defined by the ridl reference §16.
//!   [`RIDL_CATALOG`].
//! - `RSDL-…` — rsdl system rules, defined by the rsdl reference §16.
//!   [`RSDL_CATALOG`].
//! - `MANI-…` — manifest, lockfile, cache, and fetch: the manifest `0xx` codes
//!   and the distribution `1xx` codes. [`MANI_CATALOG`].
//!
//! This module is the SSOT the error index reads. Every code is declared
//! once, by [`diag_codes!`], which expands one entry into both the `DiagCode`
//! constant and its catalogue row — a code with no entry cannot be written
//! (ADR-0008 decision 21). A catalogue lists a code even when no pass emits it
//! yet.
//!
//! # The [`FileId`] bridge
//!
//! A [`Span`] locates its range inside a file identified by an interned
//! [`FileId`]. [`SourceMap`] issues those ids: a pass that holds a file's path
//! and text calls [`SourceMap::file_id`] to obtain the id it stamps into its
//! spans. The [`SourceMap`] is the only bridge between a diagnostic and the
//! source text the renderer needs.

use rowan::{TextRange, TextSize};
use serde::{Serialize, Serializer};

pub mod render;
pub mod sarif;

pub use render::render;

/// A stable diagnostic code, e.g. `"FORM-101"` or `"TYPL-108"` (ADR-0007
/// decision 2). The empty string means "no code yet" — a diagnostic that has
/// not been assigned a catalogue code renders as a plain message.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize)]
#[serde(transparent)]
pub struct DiagCode(pub &'static str);

impl DiagCode {
    /// The code string.
    pub fn as_str(&self) -> &'static str {
        self.0
    }

    /// Whether this is the sentinel "no code yet" value.
    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }

    /// The sentinel for a diagnostic that carries no catalogue code yet, such
    /// as the checker's "expected a type, but `X` names a constant / an
    /// interface" errors (typl §16 defines no code for either) or the Rust
    /// backend's codegen error. A diagnostic carrying it renders with no code
    /// after its severity word (`error:`, `warning:`), and the book harness
    /// can never allow one.
    pub const NONE: DiagCode = DiagCode("");
}

/// Declares every diagnostic code exactly once (ADR-0008 decision 21).
///
/// One entry expands to both the `DiagCode` constant and the [`CatalogEntry`]
/// that names it, so a code with no catalogue entry cannot be written: there is
/// no second list to forget.
///
/// A Warning or Info row ends with `lint = "<name>"`, which becomes
/// [`CatalogEntry::lint`]; a row without it gets `None`. The guard
/// `lint_names_are_present_exactly_on_warnings_and_infos_and_unique` checks
/// which rows carry a name.
///
/// A lint row may follow its name with `default = allow`, which sets
/// [`CatalogEntry::allow_by_default`] (ADR-0024 decision 1). `allow` is the
/// only default a row can declare: any other word is a compile error. The
/// guard `allow_by_default_is_only_on_warning_or_info_rows` checks that only a
/// lint row declares it.
///
/// The macro also generates [`ALL_CATALOGS`], which the guards read to find
/// every catalogue. That makes it invocable only once **per module** — a second
/// invocation beside this one redefines the constant and the crate stops
/// compiling. It does **not** make it invocable once per crate: a second
/// invocation inside a child module of `diag` compiles, and its catalogue is
/// invisible to `ALL_CATALOGS` here. What covers that case is
/// `codes_written_as_string_literals_are_all_catalogued`, and it covers it for a
/// structural reason rather than by luck — `$code:literal` guarantees every code
/// the macro declares is spelled as a literal in a `.rs` file, so a catalogue
/// the guards cannot see still puts its codes where the scan can.
///
/// This replaces the pair of hand-maintained arrays `FORM_CATALOG` and
/// `MANI_CATALOG` carried before the interaction layer's codes joined the
/// family catalogue, each guarded by a test that compared it against a *second
/// hand-written list inside the test*. That pair checked that two lists agreed;
/// it never checked either against the codes actually declared, so a constant
/// added to neither compiled and turned nothing red. `RIDL` and `TYPL` had no
/// catalogue at all.
///
/// The remedy available in `crates/ridl-diff` — make the guard an exhaustive `match`
/// and let the compiler enforce totality — does not exist here: `DiagCode` is a
/// newtype over `&'static str`, not an enum, so there is no variant set to match
/// on. Declaring the constant and its entry from one line is the shape that
/// works for a newtype.
macro_rules! diag_codes {
    (@lint) => { None };
    (@lint $lint:literal) => { Some($lint) };
    (@allow) => { false };
    (@allow allow) => { true };
    (
        $(
            $(#[$catalog_doc:meta])*
            $catalog:ident {
                $(
                    $(#[$code_doc:meta])*
                    $konst:ident = $code:literal, $severity:ident,
                        $summary:literal $(, lint = $lint:literal $(, default = $default:ident)?)?;
                )+
            }
        )+
    ) => {
        impl DiagCode {
            $($(
                $(#[$code_doc])*
                pub const $konst: DiagCode = DiagCode($code);
            )+)+
        }

        $(
            $(#[$catalog_doc])*
            pub const $catalog: &[CatalogEntry] = &[
                $(CatalogEntry {
                    code: DiagCode::$konst,
                    severity: Severity::$severity,
                    summary: $summary,
                    lint: diag_codes!(@lint $($lint)?),
                    allow_by_default: diag_codes!(@allow $($($default)?)?),
                },)+
            ];
        )+

        /// Every catalogue this module declares, each paired with its constant's
        /// name. The error index reads this rather than naming the
        /// catalogues one at a time, and so do the guards below.
        pub const ALL_CATALOGS: &[(&str, &[CatalogEntry])] = &[
            $((stringify!($catalog), $catalog),)+
        ];

        /// Each constant's name paired with the code string it expands to, so a
        /// guard can check the two agree. Generated rather than written down —
        /// a hand-written copy would be the shadow this macro exists to remove.
        #[cfg(test)]
        const CODE_CONSTANT_NAMES: &[(&str, &str)] = &[
            $($((stringify!($konst), $code),)+)+
        ];
    };
}

/// The `RIDL-` codes retired from the catalogue. A code is never renumbered or
/// reused (ADR-0008 decision 13). The interface lock (lock design §9) retired
/// RIDL-146 to RIDL-148, which guarded the slot model of a service's list — a
/// shape re-declared under a service-level `reserved` name, one interface name on two shapes, and a
/// nameless service-level tombstone — and left the catalogue with that model
/// on 2026-09-15. Held as integers rather than `"RIDL-146"` literals, because
/// a string literal of a code that is in no catalogue fails
/// `codes_written_as_string_literals_are_all_catalogued`; the guard
/// `retired_ridl_codes_are_never_redeclared` keeps the numbers out of
/// [`RIDL_CATALOG`].
///
/// RIDL-415 (`package-fan-out`) was a design-lint calibration candidate that
/// did not ship; its number is retired too.
///
/// RIDL-150 (`payload-above-ceiling`) was retired on 2026-10-30 (ADR-0030
/// decision 7 as amended): the error RIDL-157 reports the case it reported.
///
/// RIDL-158 (an `open` enum or enum set in a package that podbuf encodes) was
/// retired on 2026-11-01 (ADR-0031 decision 12): the podbuf codec and the C
/// header carry an open declaration, so the case it refused is valid.
///
/// RIDL-140 (a duplicate `service` name across the workspace) was retired
/// (ADR-0034 decision 6): a service is a symbol of its package, so its global
/// name is unique unless two packages share a name, which MANI-014 (two units)
/// and MANI-023 (two directories of one unit) refuse when the unit loads, and
/// a second declaration of a name within a package is TYPL-009.
pub const RETIRED_RIDL_CODES: &[u16] = &[140, 146, 147, 148, 150, 158, 415];

/// The lint names of retired codes. A released lint name is a stable contract
/// (ADR-0024 decision 7): a `ridl.toml` refers to it, so the name of a retired
/// lint is never given to another row. `retired_lint_names_are_never_reused`
/// keeps each name out of every catalogue. A `[lints]` key that names one is
/// an unknown lint name and draws MANI-010 (ADR-0024 decision 11).
pub const RETIRED_LINT_NAMES: &[&str] = &["payload-above-ceiling"];

/// The `TYPL-` codes retired without shipping. TYPL-223
/// (`inconsistent-abbreviation`) was a design-lint calibration candidate that
/// the corpus calibration did not ship; its number is never reused.
/// `retired_typl_codes_are_never_redeclared` keeps it out of [`TYPL_CATALOG`].
pub const RETIRED_TYPL_CODES: &[u16] = &[223];

/// The `RSDL-` codes retired from the catalogue, which are the codes of rsdl
/// reference §16.3. All except RSDL-308 were in force in rsdl v0.1. RSDL-308 (a
/// component requires an interface listed by a service it offers) was removed
/// when such a `requires` line became accepted (rsdl reference §3.2).
/// `retired_rsdl_codes_are_never_redeclared` keeps each number out of
/// [`RSDL_CATALOG`].
pub const RETIRED_RSDL_CODES: &[u16] = &[
    301, 302, 303, 304, 308, 401, 402, 404, 405, 407, 501, 503, 703, 802, 902, 950,
];

diag_codes! {
    /// The FORM catalogue (ADR-0007 decision 2): lexical `0xx`, parse `1xx`, and
    /// the attribute-semantics codes 106-108 the checker emits for the general
    /// form §4.3 allow-list. Every FORM code is listed even when no pass emits
    /// it yet, so the error index has one authoritative source. FORM diagnostics
    /// are all errors.
    FORM_CATALOG {
        /// Invalid character.
        FORM_001 = "FORM-001", Error,
            "invalid character";

        /// Unterminated string literal.
        FORM_002 = "FORM-002", Error,
            "unterminated string literal";

        /// Unterminated regex literal.
        FORM_003 = "FORM-003", Error,
            "unterminated regex literal";

        /// Unterminated block comment.
        FORM_004 = "FORM-004", Error,
            "unterminated block comment";

        /// Leading zeros in an integer literal.
        FORM_005 = "FORM-005", Error,
            "leading zeros in integer literal";

        /// Expected a specific token, or a construct the grammar admits here.
        /// Most call sites name a token (`` expected `]` ``); the interaction
        /// positions name the shapes instead — a return type is one of four,
        /// and saying which is the point of the message.
        FORM_101 = "FORM-101", Error,
            "expected a specific token, or a construct the grammar admits here";

        /// Unexpected token — also the code for a literal the reference grammar
        /// does not admit, such as a string literal with an invalid escape
        /// (typl reference §2.6), and for nesting past the depth the
        /// parser follows (`MAX_TYPE_DEPTH` in `ridl-syntax`): a type, an
        /// attribute value, a parenthesised group, or an expression tree,
        /// whose height each binary operator, member access, group and
        /// prefix raises by one level.
        FORM_102 = "FORM-102", Error,
            "unexpected token";

        /// Unclosed delimiter.
        FORM_103 = "FORM-103", Error,
            "unclosed delimiter";

        /// Missing `package` declaration.
        FORM_104 = "FORM-104", Error,
            "missing `package` declaration";

        /// Reserved word used as an identifier.
        FORM_105 = "FORM-105", Error,
            "reserved word used as an identifier";

        /// Unknown attribute key — not a key in the attribute registry (general form §4.3).
        FORM_106 = "FORM-106", Error,
            "unknown attribute key";

        /// Attribute key not allowed on this declaration kind (general form §4.3).
        FORM_107 = "FORM-107", Error,
            "attribute key not allowed on this declaration kind";

        /// Duplicate attribute key in one `[ ]` block (general form §4.3).
        FORM_108 = "FORM-108", Error,
            "duplicate attribute key in one block";
    }

    /// The typl catalogue (ADR-0008 decision 21): every `TYPL-` code declared in
    /// this module, with the severity the typl reference §16 tables classify it
    /// at. Five codes the reference documents are absent because no constant
    /// declares them and no pass emits them — TYPL-107, TYPL-112, TYPL-205, and
    /// the two `@labels` assurance codes TYPL-402 and TYPL-403 (TYPL-401 is
    /// declared, as `broken-doc-link`, under ADR-0026). That inventory
    /// is recorded in issue #172; closing it means minting the constants, which
    /// is a change to what the compiler declares, not a catalogue edit.
    TYPL_CATALOG {
        /// More than one `package` declaration in a single file (typl §16.1).
        /// Emitted by the package loader.
        TYPL_001 = "TYPL-001", Error,
            "more than one `package` declaration in a file";

        /// Package name does not mirror the directory path relative to the
        /// manifest root (typl §16.1, ADR-0002 §1). Emitted by the package loader.
        /// Single-file mode is exempt.
        TYPL_002 = "TYPL-002", Error,
            "package name does not mirror the directory path";

        /// Wildcard, relative, or re-exporting import (typl §16.1, ADR-0002 §2).
        /// Emitted by the resolver.
        TYPL_003 = "TYPL-003", Error,
            "wildcard, relative, or re-exporting import";

        /// Circular package imports (typl §16.1, ADR-0002 §6). Emitted by the
        /// resolver from a depth-first walk over package import edges.
        TYPL_004 = "TYPL-004", Error,
            "circular package imports";

        /// A public declaration exposes an `internal` type in its fields, arms,
        /// backing, or a range-bound constant (typl §3.3, §16.1). Emitted by the
        /// checker over every top-level declaration, the ridl `interface`
        /// and `service` included: an interaction payload, parameter, return arm,
        /// or stream element is an exposure position exactly as a struct field is.
        /// A `service` naming an `internal` interface is RIDL-143 instead.
        TYPL_005 = "TYPL-005", Error,
            "a public declaration exposes an `internal` type";

        /// Conflicting imports without an alias (typl §16.1, ADR-0002 §2).
        /// Emitted by the resolver.
        TYPL_006 = "TYPL-006", Error,
            "conflicting imports without an alias";

        /// Unused import (typl §16.1). Emitted by the resolver as a warning.
        TYPL_007 = "TYPL-007", Warning,
            "unused import", lint = "unused-import";

        /// Import alias without an actual collision (typl §16.1, ADR-0002 §2).
        /// Emitted by the resolver as a warning.
        TYPL_008 = "TYPL-008", Warning,
            "import alias without an actual collision", lint = "unneeded-import-alias";

        /// Duplicate definition of the same name in a package (typl §16.1).
        TYPL_009 = "TYPL-009", Error,
            "duplicate definition of the same name in a package";

        /// A package declaring a name the compiler provides itself (typl
        /// §3.1, §16.1). Error, and not a warning, because such a package can
        /// never work: `ridl.std` is implicitly imported by every package
        /// (typl §3.2) rather than resolved through an import, so a user copy
        /// is unreachable by its own name. In package and workspace mode the
        /// generated artifact is overwritten by the standard package's too,
        /// because the output base is the package name; in single-file mode
        /// the base is the file stem, so that second consequence follows only
        /// when the stem is itself `ridl.std`, whatever the extension.
        /// Reported on the `package` declaration, in a workspace member and
        /// in single-file mode alike.
        TYPL_010 = "TYPL-010", Error,
            "package name is reserved for a package the compiler provides";

        /// A type reference names no visible declaration (typl §3.2, §3.3,
        /// §16.1): the path resolves neither in the package's own scope, nor
        /// in `ridl.std`, nor through an import, nor as a qualified
        /// `pkg.Name` — a qualified reference to another package's `internal`
        /// declaration included. Emitted by the checker on the written path,
        /// in every position that takes a type reference — for example a
        /// field, a parameter, a query return, a stream element, a payload,
        /// a union arm, a map key or a constant's type. A reference that resolves to a declaration of the
        /// wrong kind (a constant, an interface) is a different error and
        /// still carries no code (driftsys/ridl#543).
        TYPL_011 = "TYPL-011", Error,
            "type reference names no visible declaration";

        /// `integer` without a range constraint (typl §16.2). Warning.
        TYPL_101 = "TYPL-101", Warning,
            "`integer` without a range constraint", lint = "unbounded-integer";

        /// `float` without both a range and a `step` (typl §16.2). Warning.
        TYPL_102 = "TYPL-102", Warning,
            "`float` without both a range and a `step`", lint = "unbounded-float";

        /// `string`/`bytes` without explicit bounds — the default `[0..256]` is
        /// applied (typl §4.4–§4.5, §16.2). Warning.
        TYPL_103 = "TYPL-103", Warning,
            "`string`/`bytes` without explicit bounds", lint = "unbounded-length";

        /// Range or length bound `min > max` (typl §16.2).
        TYPL_104 = "TYPL-104", Error,
            "range or length bound `min > max`";

        /// `step` type mismatch, non-positive, or larger than the range
        /// (typl §16.2), or written on a `string`/`bytes` length (§5.3). Also
        /// reports a range, length or count bound that names a non-numeric
        /// constant (§5.3, §12.3).
        TYPL_105 = "TYPL-105", Error,
            "`step` type mismatch, non-positive, or larger than the range";

        /// A pattern that is not a typl I-Regexp (typl §2.7). Groups nest at
        /// most 250 levels; quantifier bounds are compared as exact integers
        /// and a maximum below the minimum is refused. Emitted by the checker.
        TYPL_106 = "TYPL-106", Error,
            "invalid regex syntax in `matches` or a regex `const`";

        /// A constant violates its declared type constraints, refers to no
        /// constant value or negates a non-numeric value (typl §6.1, §16.2).
        TYPL_108 = "TYPL-108", Error,
            "`const` value violates its declared type constraints";

        /// Init (`= value`) incompatible with the type/field constraints
        /// (typl §16.2).
        TYPL_109 = "TYPL-109", Error,
            "init `= value` incompatible with the type or field constraints";

        /// Unknown or malformed UCUM unit expression (typl §16.2).
        TYPL_110 = "TYPL-110", Error,
            "unknown or malformed UCUM unit expression";

        /// Integer range bound, length or count bound, `reserved` value or
        /// enumset bit position outside its domain, including a length or count
        /// bound that is negative, fractional or a non-numeric literal
        /// (typl §4.2, §5.3, §12.3, §16.2).
        TYPL_111 = "TYPL-111", Error,
            "integer bound or `reserved` value outside its domain";

        /// Type has no derivable init value and no declared `= value`
        /// (typl §5.8, §16.2). Info — escalated to an error only by consumers
        /// that require an init (e.g. a ridl signal payload).
        TYPL_115 = "TYPL-115", Info,
            "type has no derivable init value and no declared `= value`", lint = "no-init-value";

        /// `string` bound above 16,256 characters or `bytes` bound above 65,280
        /// bytes (typl §4.4–§4.5, §16.2; ADR-0030 decision 7). Warning. The
        /// largest payload of any kind is 65,280 bytes.
        TYPL_116 = "TYPL-116", Warning,
            "`string`/`bytes` bound above what the largest payload of any kind can carry", lint = "bound-above-transfer";

        /// The pattern constraint keyword written `match`, which `matches`
        /// replaces (typl §16.2, §17.7). Warning. Emitted by the checker.
        TYPL_117 = "TYPL-117", Warning,
            "`match` written for the pattern constraint keyword `matches`", lint = "old-match-keyword";

        /// Array without explicit bounds (typl §16.3).
        TYPL_201 = "TYPL-201", Error,
            "array without explicit bounds";

        /// Map without explicit bounds (typl §16.3).
        TYPL_202 = "TYPL-202", Error,
            "map without explicit bounds";

        /// Enum values not unique / not explicitly assigned (typl §16.3).
        TYPL_203 = "TYPL-203", Error,
            "enum values not unique or not explicitly assigned";

        /// Union arm with a primitive type (typl §16.3).
        TYPL_204 = "TYPL-204", Error,
            "union arm with a primitive type";

        /// Recursive composite reference, direct or transitive (typl §16.3).
        TYPL_206 = "TYPL-206", Error,
            "recursive composite reference, direct or transitive";

        /// Enumset bit positions not unique (typl §16.3).
        TYPL_207 = "TYPL-207", Error,
            "enumset bit positions not unique";

        /// `string`/`bytes` used directly as a field type (typl §16.3).
        TYPL_208 = "TYPL-208", Error,
            "`string`/`bytes` used directly as a field type";

        /// Map key is not a named string type or a primitive (typl §16.3).
        TYPL_209 = "TYPL-209", Error,
            "map key is not a named string type or a primitive";

        /// Field, arm, or enum value re-declared under a `reserved` name or value
        /// (typl §16.3).
        TYPL_210 = "TYPL-210", Error,
            "field, arm, or enum value re-declared under a `reserved` entry";

        /// Duplicate `reserved` entry (typl §16.3). Warning. The "dangling"
        /// half of the §16.3 rule (a name/value never previously used) needs the
        /// previous IR snapshot and belongs to `ridl-diff`.
        TYPL_211 = "TYPL-211", Warning,
            "duplicate `reserved` entry", lint = "duplicate-reserved";

        /// `error` modifier on a declaration other than `enum`, `struct`, `union`
        /// (typl §16.3).
        TYPL_212 = "TYPL-212", Error,
            "`error` modifier on a declaration other than `enum`, `struct`, `union`";

        /// Union mixing error and non-error arms without the result-union shape
        /// (typl §16.3).
        TYPL_213 = "TYPL-213", Error,
            "union mixes error and non-error arms without the result-union shape";

        /// `error union` containing a non-error-typed arm (typl §16.3).
        TYPL_214 = "TYPL-214", Error,
            "`error union` contains a non-error-typed arm";

        /// A field name declared twice in one struct or one tuple (typl §7,
        /// §11, §16.3). Distinct from RIDL-149: that code fires when two
        /// distinct struct field names collide only after a pinned name
        /// transform, and this one fires when the two source names are
        /// already the same, before any transform runs. Both fields still
        /// lower — this check reports and does not drop.
        TYPL_215 = "TYPL-215", Error,
            "field name declared twice in one struct or one tuple";

        /// An enum value name declared twice in one `enum` (typl §8, §16.3).
        /// Distinct from RIDL-149: that code fires when two distinct source
        /// names collide only after a pinned name transform, and this one
        /// fires when the two source names are already the same, before any
        /// transform runs. TYPL-203 checks the values' integers, not their
        /// names, so it does not cover this case.
        TYPL_216 = "TYPL-216", Error,
            "enum value name declared twice in one enum";

        /// A union arm name declared twice in one `union` (typl §10, §16.3).
        /// Distinct from RIDL-149: that code fires when two distinct source
        /// names collide only after a pinned name transform, and this one
        /// fires when the two source names are already the same, before any
        /// transform runs.
        TYPL_217 = "TYPL-217", Error,
            "union arm name declared twice in one union";

        /// A bit name declared twice in one standalone `enumset` (typl §9.1,
        /// §16.3). TYPL-207 checks the bits' positions, not their names, so
        /// it does not cover this case. A derived `enumset` copies its bits
        /// from the backing enum, where a repeated name is TYPL-216.
        TYPL_218 = "TYPL-218", Error,
            "enumset bit name declared twice in one enumset";

        /// A standalone `enumset` bit position that is not a number with an
        /// integer value — a string, a boolean, a fractional number, a regex,
        /// or a constant reference, even one naming an integer constant (typl
        /// §9.1, §16.3). `1.0` has an integer value and is accepted as bit 1. The bit has no position to lower, so it is left out of the
        /// IR. An integer outside the `int64` domain is TYPL-111, not this
        /// code. A non-integer `enum` value is TYPL-203.
        TYPL_219 = "TYPL-219", Error,
            "enumset bit position is not a number with an integer value";

        /// A `matches` pattern or regex `const` that the checker accepts and
        /// the Rust `regex` crate cannot compile, such as one over the crate's
        /// size limit. Emitted by the checker.
        TYPL_220 = "TYPL-220", Error,
            "regex pattern the Rust `regex` crate cannot compile";

        /// One exact site name is used with different canonical units across
        /// the checked workspace. Emitted by the design lint pass. Info from
        /// the corpus calibration (`evals/calibration/summary.md`).
        TYPL_222 = "TYPL-222", Info,
            "one field name used with different units", lint = "inconsistent-unit";

        // TYPL-223 (`inconsistent-abbreviation`) was a calibration candidate
        // that the corpus calibration did not ship; the number is not reused.

        /// Two differently named declarations have equal field or variant sets.
        /// Emitted by the design lint pass. Info from the corpus calibration
        /// (`evals/calibration/summary.md`).
        TYPL_224 = "TYPL-224", Info,
            "duplicate declaration shape", lint = "duplicate-shape";

        /// A declared enum value is outside the int32 domain (typl §8).
        /// Emitted by the checker for strict and open enums.
        TYPL_225 = "TYPL-225", Error,
            "enum value outside the `int32` range";

        /// A `matches` clause that cannot apply (typl §4.4, §5.4): a `matches` on
        /// `bytes`, or a `matches` that names no constant or a constant that is
        /// not a regex. No pattern would be checked. Emitted by the checker.
        TYPL_226 = "TYPL-226", Error,
            "`matches` clause that cannot apply";

        /// A strict `enum` that declares no value, or a `union` that declares
        /// no arm (typl §8, §10): no value of the type exists. An `open enum`
        /// without a value is legal and draws TYPL-413.
        TYPL_227 = "TYPL-227", Error,
            "strict enum or union declares no value or arm";

        /// Stream type `<T>` outside interaction position (typl §16.4, ridl
        /// §12.3). Emitted by the parser in a `.typl` parse and by the checker
        /// for struct fields and collections in a `.ridl` file.
        TYPL_301 = "TYPL-301", Error,
            "stream type `<T>` outside interaction position";

        /// Timing annotation or duration literal in a typl context (typl §16.4).
        TYPL_302 = "TYPL-302", Error,
            "timing annotation or duration literal in a typl context";

        /// `require`/`ensure` attribute in a typl context (typl §16.4): the two
        /// contract attributes at declaration-start position in a `.typl` parse.
        /// Emitted by the parser as a bare string literal rather than
        /// through this constant — see `codes_written_as_string_literals_are_all
        /// _catalogued`.
        TYPL_303 = "TYPL-303", Error,
            "`require`/`ensure` attribute in a typl context";

        /// Interaction declaration in a typl context (typl §16.4, ADR-0007
        /// decision 10): one of the nine ridl words at declaration-start position
        /// in a `.typl` parse. Emitted by the parser.
        TYPL_304 = "TYPL-304", Error,
            "interaction declaration in a typl context";

        /// A doc link or an `@see` target that does not resolve (typl §14,
        /// §16.5; ADR-0026): the name is unknown, is `internal` in another
        /// package, or names no member of the declaration. Warning. Emitted by
        /// the checker, which resolves every link candidate.
        TYPL_401 = "TYPL-401", Warning,
            "doc link or `@see` target that does not resolve", lint = "broken-doc-link";

        /// Blank line between a doc comment and its carrier (typl §14, §16.5;
        /// ADR-0026 extends it from declarations to every carrier). Warning.
        /// Emitted by the doc lints (`ridl_sem::doc_lint`).
        TYPL_404 = "TYPL-404", Warning,
            "blank line between a doc comment and its carrier", lint = "detached-doc-comment";

        /// `@deprecated` doc tag without a reason string (typl §14.2, §16.5).
        /// Warning. Emitted by the checker.
        TYPL_405 = "TYPL-405", Warning,
            "`@deprecated` doc tag without a reason string", lint = "deprecated-without-reason";

        /// A covered item with no doc (ADR-0026): a declaration that is not
        /// `internal`, a member of one, or an rsdl declaration. A doc made only
        /// of tags counts as missing. Warning. Emitted by the doc lints
        /// (`ridl_sem::doc_lint`).
        TYPL_406 = "TYPL-406", Warning,
            "item without a doc comment", lint = "missing-docs";

        /// Doc comment in a position that is not a carrier (ADR-0026): before
        /// `package`, an `import`, a return type or an attribute block, or at
        /// the end of a file or a body. Warning. Emitted by the doc lints
        /// (`ridl_sem::doc_lint`).
        TYPL_407 = "TYPL-407", Warning,
            "doc comment in a position that is not a carrier", lint = "misplaced-doc-comment";

        /// A doc tag other than `@see`, `@since`, `@deprecated` and `@labels`
        /// (typl §14.2, ADR-0026). Warning. Emitted by the doc lints
        /// (`ridl_sem::doc_lint`).
        TYPL_408 = "TYPL-408", Warning,
            "doc tag other than `@see`, `@since`, `@deprecated` and `@labels`", lint = "unknown-doc-tag";

        /// `@see` or `@since` with a missing or malformed value (ADR-0026).
        /// Warning. Emitted by the doc lints (`ridl_sem::doc_lint`).
        TYPL_409 = "TYPL-409", Warning,
            "`@see` or `@since` with a missing or malformed value", lint = "malformed-doc-tag";

        /// Doc comment written as `/** */` (ADR-0026). Warning, `allow` by
        /// default, so a project opts in to requiring `///`. Emitted by the
        /// doc lints (`ridl_sem::doc_lint`).
        TYPL_410 = "TYPL-410", Warning,
            "doc comment written as `/** */`", lint = "doc-comment-style", default = allow;

        /// A `// lint: allow …` directive names a lint that raises no
        /// diagnostic inside the directive's scope (ADR-0024 decision 18).
        /// Info. Emitted by `ridl_core::lint::report_lint_directives`.
        TYPL_411 = "TYPL-411", Info,
            "lint directive allows a lint that no diagnostic in its scope raises", lint = "unused-lint-directive";

        /// A `//` comment that starts with `lint:` and is not a valid
        /// directive (ADR-0024 decision 18): a word other than `allow`, no
        /// lint name, a name that is not a lint name, a name of a directive lint,
        /// no reason, or no declaration to apply to. Info. Emitted by
        /// `ridl_core::lint::report_lint_directives`.
        TYPL_412 = "TYPL-412", Info,
            "malformed lint directive", lint = "malformed-lint-directive";

        /// An `open enum` that declares no value, or an `open enumset` that
        /// declares no bit (typl §8.1): nothing has a name, so every value is
        /// unknown. Warning. Emitted by the checker
        /// (`ridl_sem::check`).
        TYPL_413 = "TYPL-413", Warning,
            "open enum or enum set declares no value or bit", lint = "open-enum-without-values";
    }

    /// The ridl catalogue (ADR-0008 decision 21): every `RIDL-` code declared in
    /// this module, with the severity the ridl reference §16 tables classify it
    /// at. RIDL-141 to RIDL-145 sit in the 1xx band while the reference
    /// lists them under the §16.4 evolution table — a documented anomaly kept
    /// as written (ADR-0008 decision 6). RIDL-111 is reserved by ADR-0008
    /// decision 21 and is not declared yet, so it is absent here too.
    ///
    /// Adding a code here does **not** make it show up in a corpus fixture.
    /// `RIDL_PROFILE_CODES` in `crates/ridlc/tests/corpus.rs` — the list that
    /// gives every ridl code a living example — is a list of code *strings*
    /// with no link to these constants, so a code minted here and omitted there
    /// is caught by a string-set equality standing beside the declaration
    /// (`ridl_profile_codes_match_the_catalogue`) rather than by the declaration
    /// itself. Decision 21 asks the declare-once mechanism to cover that list as
    /// well, and it does not: the list carries a `Provoked` discriminator this
    /// catalogue has no equivalent of. Stated here as decision 21 requires; the
    /// gap is separate work, tracked in issue #172.
    RIDL_CATALOG {
        /// `signal` or `event` without a timing annotation — the default
        /// `[100ms..1000ms]` (or the configured `[defaults].timing`) is applied
        /// (ridl §9.1, §16.1). Warning. Emitted by the checker.
        RIDL_100 = "RIDL-100", Warning,
            "`signal` or `event` without a timing annotation", lint = "missing-timing";

        /// A range annotation `@[X..Y]` whose lower bound exceeds its upper bound
        /// (ridl §9.2, §16.1). It also fires on a `command` or a `query`
        /// written `@[X..]` whose call throttle is longer than the default
        /// response bound the member takes (ridl §9.3), unless the range did
        /// not parse whole: such a range draws FORM-101 and no RIDL-101 from
        /// the default maximum. A range with a bound that drew FORM-102 draws no
        /// RIDL-101. Emitted by the checker.
        RIDL_101 = "RIDL-101", Error,
            "timing range `@[X..Y]` with `X > Y`, also an `@[X..]` on a `command` or a `query` whose default maximum is shorter than X";

        /// A timing duration that is zero or negative (ridl §9.2, §16.1), or
        /// above the largest duration of ridl §2.1. Emitted by the checker.
        RIDL_102 = "RIDL-102", Error,
            "timing duration that is zero, negative or above the largest duration";

        /// A strict-periodic `@Xms` annotation on a kind other than `signal` —
        /// the isochronous mode belongs to state alone (ridl §9.2, §16.1).
        /// Widened from "on an `event`" by ADR-0015 decision 6 when `command`
        /// and `query` gained the range form: the same rule, stated
        /// over the three kinds it excludes instead of one. Emitted by the
        /// checker.
        RIDL_103 = "RIDL-103", Error,
            "strict-periodic `@Xms` on a kind other than `signal`";

        /// Explicit return type on a `command` — a command always returns `()`
        /// (ridl §6.1, §16.1). Emitted by the checker.
        RIDL_104 = "RIDL-104", Error,
            "explicit return type on a `command`";

        /// `query` returning `()` — use `command` (ridl §7.1, §16.1). Emitted by
        /// the checker.
        RIDL_105 = "RIDL-105", Error,
            "`query` returning `()`";

        /// A timing annotation on `fixed` — the one kind that carries none —
        /// or an attribute block on `fixed` (ridl §8, §9, §16.1). Emitted by
        /// the checker.
        ///
        /// Narrowed by ADR-0015 decision 6: `command` and `query` admit
        /// the range form now, so the two RPC kinds left this rule and only
        /// `fixed` remains in both halves. The callables drew FORM-102 until
        /// the interaction layer's codes were reconciled, so one rule sat under
        /// two codes and one of them was a parse code whose catalogue meaning
        /// is "unexpected token" — for a token the grammar accepts on purpose,
        /// precisely so the narrowing can be a semantic rule with a semantic
        /// message.
        RIDL_106 = "RIDL-106", Error,
            "timing annotation on `fixed`, or attribute block on `fixed`";

        /// Type declaration inside an `interface` or `service` body — typl
        /// declarations live at package level (ridl §14.1, §16.1).
        ///
        /// Emitted by the **parser**, as a bare string literal (`ridl-syntax`
        /// cannot reference [`DiagCode`]), at the point where it recognises the
        /// keyword and recovers the declaration into an `ErrorNode`. The
        /// checker used to code that node a second time, so every RIDL-107
        /// arrived paired with a contradicting FORM-102 at the same span; the
        /// parser knows exactly what the construct is, so it is the one that
        /// names it. RIDL-403 and TYPL-304 are parser-raised for the same
        /// reason. The constant is kept for the catalogue and for the error
        /// index.
        RIDL_107 = "RIDL-107", Error,
            "type declaration inside an `interface` or `service` body";

        /// A range annotation `@[X..X]` whose bounds are equal — a degenerate
        /// range, on every kind that admits the range: on a `signal` and an
        /// `event` the rate floor equals its staleness bound, and on a
        /// `command` and a `query` the call throttle equals the response bound
        /// (ridl §9.2, §16.1; ADR-0008 decision 17). It also fires on a
        /// `command` or a `query` written `@[X..]` whose call throttle equals
        /// the default response bound the member takes (ridl §9.3), unless
        /// the range did not parse whole: such a range draws FORM-101 and no
        /// RIDL-108 from the default maximum. A range with a bound that drew
        /// FORM-102 draws no RIDL-108. Not a
        /// spelling of the strict-periodic `@Xms`, which is a separate
        /// `TimingMode`. Warning. Emitted by the checker.
        RIDL_108 = "RIDL-108", Warning,
            "degenerate timing range `@[X..X]`", lint = "degenerate-timing-range";

        /// Signal payload type has no derivable init value and no `= value`
        /// override (ridl §4.4, §16.1). Emitted by the checker.
        RIDL_109 = "RIDL-109", Error,
            "signal payload has no derivable init and no `= value` override";

        /// Signal `= value` init override violates the payload type's constraints
        /// (ridl §4.4, §16.1). Emitted by the checker.
        RIDL_110 = "RIDL-110", Error,
            "signal `= value` init override violates the payload constraints";

        /// A `command` or `query` with no declared response bound — no `@`
        /// annotation at all, or the half-open `@[min..]` that declares a
        /// throttle only (ridl §9.3, §16.1; ADR-0015 decisions 4 and 6). The
        /// checker applies the response-bound default for the member's kind —
        /// `[defaults].command_timing` or `[defaults].query_timing`, or the
        /// built-in `[..1s]` or `[..3s]` — and this warning names the bounds
        /// applied. Warning; an active profile may escalate it to an error,
        /// the same two-step §9.1 gives an untimed signal or event. The RPC
        /// counterpart of RIDL-100, kept as its own code so that the
        /// `missing-response-bound` lint level is set apart from the signal
        /// and event one. RIDL-111 is reserved for the interface-used-as-a-type
        /// error (ADR-0008 decision 21), so 112 is the first free code in the
        /// band. Emitted by the checker.
        RIDL_112 = "RIDL-112", Warning,
            "`command` or `query` takes the default response bound", lint = "missing-response-bound";

        /// A `service` names a type that is not an `interface`, and has no inline
        /// shape (ridl §14.5, §16.4). Emitted per-package by the checker. Kept in
        /// the 1xx band per ADR-0008 decision 6.
        /// Applies per shape in the service's shape list since ADR-0015
        /// decision 18: the rule is unchanged, the span reports against
        /// the offending list element.
        RIDL_141 = "RIDL-141", Error,
            "`service` names a type that is not an `interface`";

        /// The name after `service` is not one `CamelCase` identifier: a dotted
        /// name, or a one-segment name that is not `CamelCase_id` (ridl §14.5,
        /// §16.4; ADR-0034 decision 5). The code ADR-0008 decision 21 reserved
        /// for the uncoded lowercase error. A declaration that draws it binds
        /// nothing; the diagnostic carries a suggested name as a fix-it.
        /// Emitted per-package by the checker.
        RIDL_142 = "RIDL-142", Error,
            "`service` declared name is not one `CamelCase_id`";

        /// A `service` publishes an `internal` interface (ridl §14.5, §16.4).
        /// Emitted per-package by the checker's exposure pass. Distinct from
        /// TYPL-005: what leaks is an interface rather than a type, and a service
        /// takes no `internal` modifier, so the TYPL-005 remedy — make the
        /// exposing declaration internal too — does not exist here. Kept in the
        /// 1xx band beside RIDL-141 per ADR-0008 decision 6. RIDL-111 is
        /// reserved by decision 21 and not yet implemented; decision 13's allocation ledger needs the ninth
        /// entry (issue #169). Applies per shape in the service's shape list
        /// since ADR-0015 decision 18: the rule is unchanged, the span
        /// reports against the offending list element.
        RIDL_143 = "RIDL-143", Error,
            "`service` publishes an `internal` interface";

        /// Duplicate member name across a service's interfaces (ridl §14.5,
        /// §16.4; ADR-0015 decisions 16 and 18): two composed interfaces both
        /// declaring `status` would give `Name.status` two referents, which
        /// flat addressing cannot express. Emitted per-package by the checker
        /// The service codes sit in the 1xx band (see RIDL-141);
        /// RIDL-112 is minted by ADR-0015 decision 6, so 144 is the first free
        /// code.
        RIDL_144 = "RIDL-144", Error,
            "duplicate member name across a service's interfaces";

        /// The same interface named twice in one service (ridl §14.5, §16.4;
        /// ADR-0015 decision 18). Its own code rather than a fall-through to
        /// RIDL-144: listing a shape twice makes every member collide, so
        /// RIDL-144 alone would emit one diagnostic per member and bury the
        /// actual mistake. Emitted per-package by the checker; lowering
        /// keeps the first listing only, which holds the slot, and the
        /// diagnostic's secondary label points at it.
        RIDL_145 = "RIDL-145", Error,
            "the same interface named twice in one service";

        /// Two names in one scope that collide after a pinned name transform
        /// (ridl §16.4; ADR-0016 decision 3). Neither transform is
        /// injective and no case-folding transform can be, so
        /// `parseHTTPResponse` and `parseHttpResponse` both project to
        /// `parse_http_response` and a target whose namespace is snake_case
        /// would carry one identifier twice — in Rust, one trait with two
        /// methods of the same name, or one function with two identically
        /// named arguments. The projection contract's injectivity obligation
        /// is discharged here, on the package, because it cannot be carried
        /// by the function. Its own code rather than RIDL-402 — that rule is
        /// the same name declared twice — because the remedy differs: these
        /// names are distinct in source and only their projections collide.
        /// Scoped to the members of one interface, the parameters of one
        /// interaction (decision 4), the fields of one struct, which joined
        /// in the commit where the proto3 backend started projecting them
        /// onto proto3, the members of one tuple, checked under `snake_case`
        /// like a struct's fields (ADR-0016, amendment of 2026-11-03), the arms
        /// of one union, which joined with the ADR-0016 amendment of
        /// 2026-09-20, and the values of one enum, which joined with the
        /// amendment of 2026-09-26. The first four namespaces are checked
        /// under `snake_case` alone; a union's arms are checked under
        /// `snake_case` and `camel_case` both, because a union arm reaches
        /// both namespaces and the two collision sets are incomparable; an
        /// enum's values are checked under `pascal_case` alone, because its
        /// collision set contains `snake_case`'s. The message names the
        /// transform that collided. Emitted per-package by the checker.
        RIDL_149 = "RIDL-149", Error,
            "two names in one scope collide after a pinned name transform";

        /// A payload whose largest encoded size, in an encoding that the
        /// workspace manifest enables, is above the limit that a `[limits]`
        /// entry of its unit gives the interaction, or has no finite bound
        /// (ADR-0030 decisions 12 and 14). Error; as an error code it has no
        /// name and no level (ADR-0024 decision 1). Emitted by `ridlc` after
        /// lowering, for `ridl check` and `ridl build`.
        RIDL_151 = "RIDL-151", Error,
            "payload above its declared limit or with no finite bound";

        /// A `[limits.interaction]` key that names no interaction of its unit
        /// (ADR-0030 decision 12). Error. Emitted by `ridlc` after lowering,
        /// on the key in the unit's `ridl.toml`.
        RIDL_152 = "RIDL-152", Error,
            "a `[limits]` entry names no interaction of its unit";

        /// A struct, tuple or union whose largest podbuf encoding, computed
        /// from its declared bounds, is above `u32::MAX` bytes, because a
        /// `u32` offset cannot address all of it. A tuple is the argument
        /// struct a call with several parameters induces, or a tuple reply,
        /// reported on the interaction. Error; as an error code it has no
        /// name and no level. Emitted by `ridlc` when a `[backend.<name>]`
        /// table enables `podbuf`. The message names the type, or the
        /// interaction's request or reply.
        RIDL_153 = "RIDL-153", Error,
            "type too large for podbuf";

        /// A field whose array or map declares more than 65,535 elements, or
        /// whose element or entry is larger than 65,535 bytes, because the
        /// podbuf descriptor records the count and the element size as
        /// `u16`. Error; as an error code it has no name and no level.
        /// Emitted by `ridlc` when a `[backend.<name>]` table enables
        /// `podbuf`, on the field. The message names the type and the field.
        RIDL_154 = "RIDL-154", Error,
            "array or map exceeds the podbuf descriptor limits";

        /// A non-optional field marked `@deprecated` whose init value is
        /// neither declared nor derivable and whose type excludes 0, so the
        /// podbuf encoder has no valid value to write for it. Error; as an
        /// error code it has no name and no level. Emitted by `ridlc` when a
        /// `[backend.<name>]` table enables `podbuf`, on the field. The
        /// message names the type and the field.
        RIDL_155 = "RIDL-155", Error,
            "deprecated field has no valid podbuf value";

        /// A struct whose declared field order lays out in a larger podbuf
        /// head than the same fields sorted by descending alignment, and that
        /// no published baseline declares. Info. Raised by `ridl check` only
        /// when a `[backend.<name>]` table enables `podbuf`. The message names
        /// both head sizes and the saving order. A field order is wire
        /// identity once published, so the lint speaks before the first
        /// release.
        RIDL_156 = "RIDL-156", Info,
            "struct field order wastes podbuf padding", lint = "podbuf-padding-order";

        /// A payload carried by an interaction that no `[limits]` entry gives
        /// a limit, whose largest encoded size, in an encoding that the
        /// workspace manifest enables, is above the default ceiling of the
        /// interaction's kind (3,840 bytes for a `signal` and an `event`,
        /// 16,128 for a `command` and a `query`, 65,280 for a `fixed`), or
        /// has no finite bound (ADR-0030 decisions 16 and 17). Error; as an
        /// error code it has no name and no level (ADR-0024 decision 1).
        /// Emitted by `ridlc` after lowering, for `ridl check` and
        /// `ridl build`, on the interaction.
        RIDL_157 = "RIDL-157", Error,
            "payload above the default ceiling of its kind or with no finite bound";

        /// A nested member whose interface itself has a nested member (ridl
        /// §14.1, §16.4). Nesting is one level deep. Error; as an error code
        /// it has no name and no level. Emitted by the checker, on the nested
        /// member.
        RIDL_159 = "RIDL-159", Error,
            "nested member names an interface that itself has a nested member";

        /// A nested interface that reaches itself through nested members (ridl
        /// §14.1, §16.4). The depth limit makes it unreachable from source;
        /// the code exists so that raising the depth finds the check in place.
        /// Error; as an error code it has no name and no level. Emitted by the
        /// checker, on the nested member.
        RIDL_160 = "RIDL-160", Error,
            "nested interface reaches itself through nested members";

        /// A nested member that carries an `@` timing or an attribute block,
        /// a contract clause included (ridl §14.1, §16.4). Both belong to the
        /// interactions of the nested interface. Error; as an error code it
        /// has no name and no level. Emitted by the checker, on the nested
        /// member.
        RIDL_161 = "RIDL-161", Error,
            "nested member carries an `@` timing or an attribute block, a contract clause included";

        /// A public interface, or an inline service shape, that nests an
        /// `internal` interface (ridl §14.1, §16.4). The nested instances are
        /// public contract surface, as for RIDL-143. Error; as an error code
        /// it has no name and no level. Emitted by the checker, on the nested
        /// member.
        RIDL_162 = "RIDL-162", Error,
            "public interface, or inline service shape, nests an `internal` interface";

        /// A nested member whose name does not start with an ASCII lowercase
        /// letter (ridl §14.1, §16.4). Error; as an error code it has no name
        /// and no level. Emitted by the checker, on the nested member.
        RIDL_163 = "RIDL-163", Error,
            "nested member name does not start with an ASCII lowercase letter";

        /// A nested member whose type is not an interface name or
        /// `[Interface; N]` (ridl §14.1, §16.4). Error; as an error code it
        /// has no name and no level. Emitted by the checker, on the type of
        /// the nested member.
        RIDL_164 = "RIDL-164", Error,
            "nested member type is not an interface name or `[Interface; N]`";

        /// A nested member whose count is 0 or above 255 (ridl §14.1, §16.4).
        /// Error; as an error code it has no name and no level. Emitted by the
        /// checker, on the count.
        RIDL_165 = "RIDL-165", Error,
            "nested member count is 0 or above 255";

        /// A nested member that names an interface of another unit (ridl
        /// §14.1, §16.4). `ridl diff` does not compare the interfaces of a
        /// remote package, so a change there would alter the wire with no row. Error; as an error
        /// code it has no name and no level. Emitted by the checker, on the
        /// nested member.
        RIDL_166 = "RIDL-166", Error,
            "nested member names an interface of another unit";

        /// A unit or a system that holds a nested member, in a build that
        /// runs a codegen plugin whose `[backend.<name>]` table does not set
        /// `nested-members = true` (ridl §14.1, §16.4). The build writes
        /// nothing, even for an emit beside the plugin, and the message names
        /// the first such plugin. Every in-tree emit reads the member: the IR
        /// emits, `--emit codegen-model`, `--emit codegen-request`,
        /// `--emit catalog`, `--emit rust`, `--emit typescript`,
        /// `--emit proto`, `--emit flatbuffers` and `--emit podbuf` of a unit
        /// or a system, `--emit deployment` of a system, `ridl baseline` and
        /// `ridl diff`. A `rust` or `typescript` build can still draw RIDL-168
        /// (driftsys/ridl#1512). Error; as an error code it has no name and no
        /// level. Emitted by `ridlc` before any generator runs, on the nested
        /// member.
        RIDL_167 = "RIDL-167", Error,
            "nested interface members are not sent to a codegen plugin";

        /// A nested member that the output of the build cannot generate (ridl
        /// §14.1), by emit. A nested member whose
        /// interface the Rust emitter skips, in a build that emits `rust`. A
        /// nested member of an interface or an inline service body that names
        /// an interface of another package that gets no codec module, in a
        /// build that emits
        /// `typescript` with `codec = true`. The build writes nothing. Error;
        /// as an error code it has no name and no level. Emitted by `ridlc`
        /// before any generator runs, on the nested member.
        RIDL_168 = "RIDL-168", Error,
            "nested member that the Rust or TypeScript output cannot generate";

        /// Stream `<T>` on a `signal` or `event` payload (ridl §12.3, §16.2).
        /// Emitted by the checker.
        RIDL_201 = "RIDL-201", Error,
            "stream `<T>` on a `signal` or `event` payload";

        /// Stream element type not a named type, `string`, or `bytes` (ridl
        /// §12.2, §16.2). Emitted by the checker.
        RIDL_202 = "RIDL-202", Error,
            "stream element type not a named type, `string`, or `bytes`";

        /// `require` or `ensure` on `signal`, `event`, or `fixed` (ridl §13,
        /// §16.3). Emitted by the checker.
        RIDL_301 = "RIDL-301", Error,
            "`require` or `ensure` on `signal`, `event`, or `fixed`";

        /// `ensure` on `command` — a command has no result to observe (ridl §6.1,
        /// §16.3). Emitted by the checker.
        RIDL_302 = "RIDL-302", Error,
            "`ensure` on `command`";

        /// A fallible query return with no success path (ridl §10.1, §16.3; general
        /// form §6.1): a bare `error` type in return position, an `error`-typed
        /// success (left) arm of an inline `T | E`, or a non-error error (right)
        /// arm. Error. Emitted by the checker.
        RIDL_303 = "RIDL-303", Error,
            "fallible query return with no success path";

        /// An `error`-typed or result-union parameter on a `command` or `query` —
        /// failure flowing toward a provider (ridl §10.1, §16.3). Warning. Emitted
        /// by the checker.
        RIDL_304 = "RIDL-304", Warning,
            "`error`-typed or result-union parameter on a `command` or `query`",
                lint = "error-typed-parameter";

        /// An `ensure` clause that never references `result` — well-typed but
        /// suspicious (ridl §13, §16.3; expr-core specification §8). Warning.
        /// Emitted by the checker.
        RIDL_305 = "RIDL-305", Warning,
            "`ensure` clause that never references `result`", lint = "ensure-without-result";

        /// A `require`/`ensure` expression outside the guaranteed subset (ridl §13,
        /// §16.3; expr-core specification §8 — one code for the whole boundary,
        /// with a message naming the offending form). Also covers a numeric literal
        /// outside the finite binary64 range (expr-core §5.3) and a duration
        /// literal or constant above the largest duration of ridl §2.1. Emitted by
        /// the checker.
        RIDL_306 = "RIDL-306", Error,
            "`require`/`ensure` expression outside the guaranteed subset";

        /// An `error` enum declares a Stratum-2 contract-error category name
        /// (`INVALID_VALUE`, `PRECONDITION_FAILED`, `CONTRACT_BROKEN`,
        /// `UNKNOWN_INTERACTION`) — reserved vocabulary (ridl §10.2, §16.3).
        /// Warning. Emitted by the checker.
        RIDL_307 = "RIDL-307", Warning,
            "contract-error category name declared in an `error` enum",
                lint = "contract-error-name-in-enum";

        /// A named result union in query return position — the inline `T | E`
        /// spelling is canonical there (general form §6.1, ADR-0008 decision 13).
        /// Warning; the named spelling stays legal typl data, so this is a lint,
        /// not an error. Emitted by the lint pass.
        RIDL_308 = "RIDL-308", Warning,
            "named result union in query return position", lint = "named-result-union-in-query";

        /// Interaction re-declared under a `reserved` name (ridl §11, §16.4).
        /// Emitted by the checker.
        RIDL_401 = "RIDL-401", Error,
            "interaction re-declared under a `reserved` name";

        /// Duplicate interaction or nested member name in one interface body —
        /// an `interface` or a service's inline shape (ridl §14.1, §16.4).
        /// Emitted by the checker; lowering keeps the first declaration only,
        /// and the diagnostic's secondary label points at it.
        RIDL_402 = "RIDL-402", Error,
            "duplicate interaction or nested member name in one interface body";

        /// Behaviour or architecture declaration in a ridl context
        /// (ridl §16.4): a reserved word of the rmdl/rsdl profiles, or a ridl
        /// clause word, at declaration-start position in a `.ridl` parse.
        /// Emitted by the parser. The title keeps the word
        /// "user-interaction", which `ridl explain` prints; driftsys/ridl#370
        /// freed the uxdl words but changing a title is a separate change.
        RIDL_403 = "RIDL-403", Error,
            "behaviour, user-interaction, or architecture declaration in a ridl context";

        /// A query named like a mutation — `set…`, `reset…`, and the rest of the
        /// mutating verb set (ridl §7.2, §16.4): a state-mutating request belongs
        /// to `command`. Warning. Emitted by the lint pass.
        RIDL_404 = "RIDL-404", Warning,
            "query named like a mutation", lint = "query-named-like-mutation";

        /// One `error` type used as the failure arm of queries in three or more
        /// distinct interfaces — the "shared across unrelated failure domains"
        /// heuristic (ridl §10.1, §16.4). Info. Emitted by the lint pass; the
        /// threshold is three, so two interfaces stay silent.
        RIDL_405 = "RIDL-405", Info,
            "one `error` type shared across unrelated failure domains", lint = "shared-error-type";

        /// A `signal` or `event` payload whose struct re-declares envelope
        /// metadata — publication time or a frame counter (ridl §3.1, §16.4). Info;
        /// domain time distinct from transport time is legitimate, so the message
        /// says so. Emitted by the lint pass.
        RIDL_406 = "RIDL-406", Info,
            "payload struct re-declares envelope metadata", lint = "redeclared-envelope-metadata";

        /// An interaction's, struct field's or union arm's ordinal (typl §7.4)
        /// changed against a published baseline snapshot
        /// (ridl §11, general form §6.3). Warning. Emitted by the `ridl check`
        /// desk check, never by the compiler: the comparison
        /// reads a workspace-local baseline, which is outside `ridlc`'s
        /// source→IR function (ADR-0008 decisions 9 and 13). For a struct
        /// field or union arm the desk reads the verdict `ridl diff` gates
        /// on, so the two agree by construction (driftsys/ridl#533): one
        /// warning per change the diff reports as breaking **that concerns
        /// an ordinal**. A breaking change that leaves every ordinal where it
        /// is and takes none away draws nothing here — an in-place field type
        /// or constraint change is breaking and silent (driftsys/ridl#590).
        /// The ones that draw a warning are a member
        /// inserted above a live one or into a retired slot; a member
        /// removed, with or without a tombstone, because `ridl diff` does
        /// not yet match a removed composite member against the body's
        /// `reserved` entries — a tombstoned removal moves no ordinal, and
        /// the warning repeats the gate rather than disagree with it; a
        /// member whose ordinal moved in an edit that
        /// added or removed none, by a reorder or by a `reserved` entry
        /// added, moved or removed above it; and a member appended beside
        /// any of those, which the diff reports as breaking for that
        /// sibling change — the message also says when the appended struct
        /// field is breaking for its type, and tells the author to declare it
        /// optional (driftsys/ridl#598). An append alone draws nothing, not
        /// even one breaking for its type, which moves no ordinal, except an
        /// arm added to a result union, whose arms are its transport
        /// identity (ADR-0008 decision 4).
        /// The diff reports no reorder beside an addition or a removal, so
        /// the warning for an added, removed or retired member names the
        /// siblings whose ordinal changed, and a removal whose ordinal this
        /// edit gives to a new member names that member
        /// (driftsys/ridl#590). An enum value's or enum-set bit's reorder
        /// moves no wire identity (typl §8, §9) and does not draw this warning
        /// (driftsys/ridl#335); an enum value added or removed is `ridl
        /// diff`'s alone.
        RIDL_407 = "RIDL-407", Warning,
            "interaction, struct field, or union arm ordinal changed against the published \
             baseline", lint = "ordinal-changed";

        /// An interaction of an interface body the baseline being replaced
        /// declares is not carried forward as the tombstone rule requires
        /// (ridl §11), in one of four shapes: it is gone from the source with
        /// no `reserved` tombstone; the source retires it with a tombstone at
        /// an ordinal other than its own; the baseline already retired it and
        /// the source dropped the tombstone; or the source declares a live
        /// interaction under the name a tombstone retires. Error. Emitted by
        /// `ridl baseline` alone, for the interaction level only — a whole
        /// interface or service removed, a service whose form switches between
        /// inline and named, and a named-form service's shape list, are
        /// outside it. Publication is the last point at which the
        /// change can still be refused, because the snapshot about to be
        /// overwritten is the only record that the ordinal was ever taken.
        /// Distinct from RIDL-407, which is the desk-time warning that an
        /// ordinal moved and which neither classifies nor gates.
        RIDL_408 = "RIDL-408", Error,
            "interaction removed, its tombstone dropped or misplaced, or its retired name redeclared";

        /// A live entry of the package's `interfaces.lock` names an interface
        /// the package no longer declares (lock design §4, §8) — the interface
        /// was renamed or removed, and the lock does not record which. Error.
        /// Emitted by the checker on the entry's own line of the lock file,
        /// `ridlc` and `ridl` alike. The fix is `ridl lock <pkg> --retire Old`
        /// when the interface is gone, or `ridl lock <pkg> --rename Old=New`
        /// when a declaration without an entry is the same interface under a
        /// new name; the message names only `--retire` when the package has
        /// no declaration without an entry. `ridl check` adds a label naming
        /// the one `--rename` command when the published baseline shows
        /// exactly one declaration without an entry with the old interface's
        /// shape.
        RIDL_409 = "RIDL-409", Error,
            "live `interfaces.lock` entry with no declaration";

        /// The package's `interfaces.lock` is malformed (lock design §2, §8):
        /// no `next` line, `next` not greater than every entry's number, one
        /// number on two entries, one live key on two entries, or a line that
        /// does not parse — git conflict markers included. Error. Emitted by
        /// the loader, on the offending line of the lock file itself (or at
        /// the start of an empty file), so `ridlc` and `ridl` alike stop on
        /// it; the package then compiles without its lock. The fix is to
        /// resolve the conflict or restore the file from version control and
        /// run `ridl lock`.
        RIDL_410 = "RIDL-410", Error,
            "`interfaces.lock` is malformed";

        /// An interface in the snapshot `ridl baseline` is about to publish
        /// carries a provisional number — a declaration with no entry in the
        /// package's `interfaces.lock` (lock design §3, §8). A provisional
        /// number is no identity: `ridl diff` never matches on it, so a
        /// snapshot holding one records nothing a later comparison can hold
        /// the interface to. Error. Emitted by `ridl baseline` alone, at the
        /// declaration's name, for a first publication as for a replacement.
        /// The fix is plain `ridl lock`, which allocates and records the
        /// number, then publish.
        RIDL_411 = "RIDL-411", Error,
            "provisional interface number refused at publication";

        /// An interface number the published baseline holds is absent from
        /// the fresh snapshot and not among its `interfaces.lock` retired
        /// entries (lock design §4, §8) — a lock line deleted by hand, since a
        /// live entry with no declaration already fails the build with
        /// RIDL-409. Publishing would lose the only record that the number was
        /// allocated, and `next` could hand it to a later interface. Error.
        /// Emitted by `ridl baseline` alone, for a published number other
        /// than 0: a snapshot published before the lock existed carries 0,
        /// which is never allocated, and is matched by name. The fix is to
        /// restore the entry's line in `interfaces.lock` from version
        /// control, with `retired` after the number when the interface is
        /// gone, and make `next` greater than that number if it is not already.
        RIDL_412 = "RIDL-412", Error,
            "published interface number dropped without a retired entry";

        /// A parameter name declared twice in one `command` or `query`
        /// parameter list (ridl §6.1, §7.1, §16.4). Distinct from RIDL-149:
        /// that code fires when two distinct source names collide only after
        /// a pinned name transform, and this one fires when the two source
        /// names are already the same, before any transform runs. Both
        /// parameters still lower — this check reports and does not drop.
        RIDL_413 = "RIDL-413", Error,
            "parameter name declared twice in one parameter list";

        /// A declared interface has disconnected groups of members under
        /// direct named-type sharing. Info from the corpus calibration
        /// (`evals/calibration/summary.md`).
        RIDL_414 = "RIDL-414", Info,
            "interface members form disconnected type-sharing groups", lint = "low-cohesion-interface";

        // RIDL-415 (`package-fan-out`) was a calibration candidate that the
        // corpus calibration did not ship; the number is not reused. The
        // package coupling metric stays available through `ridl_metrics`.

        /// An `interfaces.lock` sits in a subdirectory of a unit (lock design
        /// §2). Warning. Emitted by the loader on the ignored file itself: a
        /// unit has one lock, the file beside its `ridl.toml`, and the loader
        /// reads no other. The fix is to move the entries into the unit's lock
        /// with `ridl lock`, then delete the file.
        RIDL_416 = "RIDL-416", Warning,
            "`interfaces.lock` in a subdirectory of a unit is not read", lint = "lock-in-subdirectory";

        /// A `.rxdl` or `.rmdl` file sits in a package directory, on disk or as
        /// an overlay. Warning. Emitted by the loader on the file itself, at
        /// the empty range 0..0, once per file and in path order within a
        /// directory: the loader compiles `.typl`, `.ridl` and `.rsdl` files,
        /// and the rxdl and rmdl profiles have no implementation
        /// (driftsys/ridl#68), so the file's declarations are not in the
        /// build. A lone `.rxdl` or `.rmdl` file given as the entry, with no
        /// manifest at or above it, does not draw this warning: the load fails
        /// with an error that names the extension. The fix is to move the
        /// declarations into a supported file, or to accept that the file is
        /// not compiled.
        RIDL_417 = "RIDL-417", Warning,
            "`.rxdl` or `.rmdl` file is not compiled: its profile is not supported", lint = "unsupported-source-file";

        /// An instance lock key of a nested member equals another lock key of
        /// the unit: an interface key, an inline shape key or another
        /// instance key (ridl §11, §14.1). Error; as an error code it has no
        /// name and no level. Emitted by the checker, on the name of the
        /// nested member, by the package that declares it.
        RIDL_418 = "RIDL-418", Error,
            "an instance lock key of a nested member equals another lock key of the unit";
    }

    /// The rsdl catalogue: every `RSDL-` code declared in this module, with the
    /// severity the rsdl reference §16.1 table classifies it at. A code is
    /// declared with the pass that raises it. The §16.2 reserved codes and the
    /// §16.3 retired codes are never declared. `RSDL_PROFILE_CODES` in
    /// `crates/ridlc/tests/corpus.rs` gives every code here a living example,
    /// and `rsdl_profile_codes_match_the_catalogue` holds the two lists equal.
    RSDL_CATALOG {
        /// `instances` is not a parenthesised list of one or more camelCase
        /// names — `()`, `instances = solo` (rsdl §5, §7, §16.1). Error. Raised
        /// by the rsdl attribute check.
        RSDL_305 = "RSDL-305", Error,
            "`instances` is not a parenthesised list of one or more camelCase names";

        /// A duplicate instance name in one component (rsdl §7, §16.1). Error.
        /// Raised by the rsdl closure check.
        RSDL_306 = "RSDL-306", Error,
            "duplicate instance name in one component";

        /// `Unit` written in source — as a declared instance name, or as the
        /// instance segment of a reference (rsdl §7, §16.1). Error. Raised by
        /// the rsdl closure check.
        RSDL_307 = "RSDL-307", Error,
            "`Unit` written in source";

        /// The same service on two `offers` lines, or the same interface on two
        /// `requires` lines, of one component (rsdl §3.2, §16.1). Error. Raised
        /// by the rsdl closure check.
        RSDL_309 = "RSDL-309", Error,
            "the same service on two `offers` lines, or the same interface on two `requires` lines, of \
             one component";

        /// An `offers` line names something that is not a service, or nothing
        /// (rsdl §3.2, §16.1). Error. Raised by the rsdl closure check.
        RSDL_310 = "RSDL-310", Error,
            "an `offers` line names something that is not a service, or nothing";

        /// A `requires` line names a service whose shape is a list of
        /// interfaces; the diagnostic lists them (rsdl §3.2, §16.1). Error.
        /// Raised by the rsdl closure check.
        RSDL_311 = "RSDL-311", Error,
            "a `requires` line names a service whose shape is a list of interfaces";

        /// A `requires` line names something that is neither an interface nor
        /// an inline-shape service, or nothing (rsdl §3.2, §16.1). Error. Raised
        /// by the rsdl closure check.
        RSDL_312 = "RSDL-312", Error,
            "a `requires` line names something that is neither an interface nor an inline-shape \
             service, or nothing";

        /// `external` written with a value — it is a flag (rsdl §5, §16.1).
        /// Error. Raised by the rsdl attribute check.
        RSDL_313 = "RSDL-313", Error,
            "`external` written with a value";

        /// A live entry of the root `instances.lock` names a component or an
        /// instance that the system does not have (rsdl §7, §16.1). Error.
        /// Raised by the driver, on the entry's line of the lock file. The
        /// message names `ridl lock --retire` when the instance is gone, and
        /// `ridl lock --rename` when an instance without an entry may be the
        /// same instance under a new name; it names `--retire` alone when
        /// every instance of the system has an entry. Not raised when the
        /// closure has errors, because the instances are then not known.
        RSDL_314 = "RSDL-314", Error,
            "live `instances.lock` entry with no instance";

        /// The root `instances.lock` is malformed (a line that does not parse,
        /// a number outside 1 to 2147483647, `next` not greater than every
        /// entry's number), or no number is left for a provisional instance
        /// (rsdl §7, §16.1). Error. A malformed file is reported by the
        /// loader on the offending line of the lock file, and the system is
        /// then numbered as if the file were absent; the exhausted range is
        /// reported by the driver at the start of the file.
        RSDL_315 = "RSDL-315", Error,
            "`instances.lock` is malformed";

        /// A closure component requires an interface that no closure service
        /// lists — a missing provider (rsdl §8, §16.1). Error. Raised by the rsdl
        /// resolution.
        RSDL_403 = "RSDL-403", Error,
            "a closure component requires an interface that no closure service lists";

        /// An interface listed by two services of the closure, raised for every
        /// interface they list (rsdl §8, §16.1). Error. Raised by the rsdl
        /// resolution.
        RSDL_408 = "RSDL-408", Error,
            "an interface listed by two services of the closure";

        /// A `requires` resolves to a redundant provider set — an offering
        /// component with more than one instance (rsdl §7, §16.1). Warning, not
        /// yet realizable: the lowering proceeds. Raised by the rsdl resolution.
        RSDL_409 = "RSDL-409", Warning,
            "a `requires` resolves to a redundant provider set", lint = "redundant-provider-set";

        /// Two closure components offer one service (rsdl §8, §16.1). Error.
        /// Raised by the rsdl resolution.
        RSDL_502 = "RSDL-502", Error,
            "two closure components offer one service";

        /// A member line names a service by its name while a declared component
        /// offers it; the diagnostic names the offerer (rsdl §6, §16.1). Error.
        /// Raised by the rsdl closure check.
        RSDL_504 = "RSDL-504", Error,
            "a member line names a service by its name while a declared component offers it";

        /// More than one `system` in the workspace (rsdl §3.1, §16.1). Error.
        /// Raised by the rsdl closure check.
        RSDL_601 = "RSDL-601", Error,
            "more than one `system` in the workspace";

        /// A `system` member line names nothing that is a component or a service
        /// (rsdl §3.1, §16.1). Error. Raised by the rsdl closure check.
        RSDL_602 = "RSDL-602", Error,
            "a `system` member line names nothing that is a component or a service";

        /// A name listed twice in one `system` body (rsdl §3.1, §16.1). Error.
        /// Raised by the rsdl closure check.
        RSDL_603 = "RSDL-603", Error,
            "a name listed twice in one `system` body";

        /// A declaration of another profile — a type, an interface, a service —
        /// at the top level of an `.rsdl` file (rsdl §2, §16.1). Error. Raised
        /// by the parser.
        RSDL_604 = "RSDL-604", Error,
            "a declaration of another profile (a type, an interface, a service) in an `.rsdl` file";

        /// An instance of a closure component with no placement in a deployment
        /// (rsdl §9, §16.1). Error; blocks that deployment only (§13). Raised by
        /// the rsdl placement check.
        RSDL_701 = "RSDL-701", Error,
            "an instance of a closure component with no placement in a deployment";

        /// A placement line names a component, instance or service outside the
        /// closure, or a name that resolves to nothing (rsdl §9, §16.1). Error.
        /// Raised by the rsdl placement check.
        RSDL_702 = "RSDL-702", Error,
            "a placement line names a component, instance or service outside the closure, or a name \
             that resolves to nothing";

        /// `deployment … for Y` where `Y` resolves to no declared `system`
        /// (rsdl §3.4, §16.1). Error. Raised by the rsdl placement check.
        RSDL_704 = "RSDL-704", Error,
            "`deployment … for Y` where `Y` resolves to no declared `system`";

        /// Two machines with one name in one deployment (rsdl §3.5, §16.1).
        /// Error. Raised by the rsdl placement check.
        RSDL_705 = "RSDL-705", Error,
            "two machines with one name in one deployment";

        /// An instance placed twice in one deployment, also `Cruise` together
        /// with `Cruise.primary` (rsdl §9, §16.1). Error. Raised by the rsdl
        /// placement check.
        RSDL_706 = "RSDL-706", Error,
            "an instance placed twice in one deployment";

        /// An `external` machine lists an implemented component (rsdl §9,
        /// §16.1). Error. Raised by the rsdl placement check.
        RSDL_707 = "RSDL-707", Error,
            "an `external` machine lists an implemented component";

        /// Two deployments with one name in the workspace (rsdl §3.4, §16.1).
        /// Error. Raised by the rsdl placement check.
        RSDL_708 = "RSDL-708", Error,
            "two deployments with one name in the workspace";

        /// A `depth`, `slots` or `budget` value that is not an integer literal
        /// within the key's range (rsdl §5, §16.1). Error, scoped to its
        /// deployment (rsdl §13). Raised by the rsdl attribute reader.
        RSDL_709 = "RSDL-709", Error,
            "a `depth`, `slots` or `budget` value that the parser reads is not an integer within its \
             range, or the key is written bare";

        /// A `file` value that is not a string of lowercase letters, digits,
        /// `.`, `_` and `-` starting and ending with a letter or a digit, a
        /// value that holds `..`, a value whose part before the first `.` is a
        /// Windows reserved device name (`con`, `prn`, `aux`, `nul`, `com1` to
        /// `com9`, `lpt1` to `lpt9`), or the key written bare (rsdl §3.4,
        /// §16.1). Error, scoped to its deployment (rsdl §13). Raised by the
        /// rsdl attribute reader.
        RSDL_710 = "RSDL-710", Error,
            "a `file` value that is not a lowercase file stem, or the key is written bare";

        /// Two deployments whose descriptor file names are equal when case is
        /// ignored (rsdl §3.4, §16.1). Error, scoped to the later deployment
        /// (rsdl §13). Raised by the rsdl placement check.
        RSDL_711 = "RSDL-711", Error,
            "two deployments whose descriptor file names are equal when case is ignored";

        /// A backend key whose namespace no configured backend claims (rsdl §5,
        /// §16.1). Warning: the key is still carried. Raised by `ridlc`, which
        /// knows the configured backends (plan decision P-B4).
        RSDL_804 = "RSDL-804", Warning,
            "a backend key whose namespace no configured backend claims",
                lint = "unclaimed-backend-key";

        /// A declared `depth` below the contract bound `ceil(max / min)` of an
        /// event a covered link consumes (rsdl §5, §16.1). Warning: the
        /// declared value replaces the bound, and occurrences alive at once
        /// can then be dropped. Raised by the rsdl depth check.
        RSDL_805 = "RSDL-805", Warning,
            "a declared `depth` is below `ceil(max / min)` for an event a covered link consumes",
                lint = "depth-below-bound";

        /// An event whose contract bound is not derivable — an explicit
        /// half-open range, or a ratio `ceil(max / min)` outside the `depth`
        /// range — consumed by a link with no declared `depth` (rsdl §5,
        /// §16.1). Warning: the ring depth of the link cannot be derived.
        /// Raised by the rsdl depth check.
        RSDL_806 = "RSDL-806", Warning,
            "an event whose contract bound is not derivable is consumed by a link with no declared `depth`",
                lint = "depth-underivable";

        /// A consumer link of the selected deployment carries an encoding that
        /// the emitted backend's `[backend.<name>] encodings` list does not
        /// name. The link's encoding follows the encoding rule of
        /// `docs/design/codegen-plugins.md`: a same-machine link carries
        /// FlatBuffers, a different-machine or off-board link carries proto3
        /// (`ridl_ir::codegen::encoding_of`). Warning: the build still writes
        /// its artifacts, without a codec for that encoding. Raised by `ridlc`
        /// on a build, once per emitted backend, because only a build knows
        /// which backends are emitted.
        RSDL_807 = "RSDL-807", Warning,
            "a link of the selected deployment carries an encoding the emitted backend's `encodings` \
             list does not name",
                lint = "link-encoding-not-emitted";

        /// A component uses an interface that has no generated Rust type, so
        /// the Rust crate has no attach table for the component. An interface
        /// has no generated type when the Rust backend skips it because its
        /// face cannot carry it, whether it is declared or the inline body of
        /// a service. A build that names no `[backend.rust] encodings` has no
        /// generated type at all and raises nothing. Warning: the crate is still written,
        /// without the marker type of the component. Raised by `ridlc`, before
        /// the lint levels apply, on a build that emits Rust with encodings for
        /// a workspace with a system.
        RSDL_808 = "RSDL-808", Warning,
            "a component uses an interface that has no generated Rust type, so the Rust crate has \
             no attach table for the component",
                lint = "component-not-attachable";

        /// A `PLATFORM` distribution holds a component whose `requires` resolves
        /// into an `APPLICATION` distribution — tier inversion; a distribution
        /// without `tier` is exempt (rsdl §3.3, §16.1). Error. Raised by the
        /// rsdl distribution check.
        RSDL_901 = "RSDL-901", Error,
            "a `PLATFORM` distribution holds a component whose `requires` resolves into an \
             `APPLICATION` distribution";

        /// A distribution member line names something outside the closure, or
        /// nothing (rsdl §3.3, §16.1). Error. Raised by the rsdl distribution
        /// check.
        RSDL_903 = "RSDL-903", Error,
            "a distribution member line names something outside the closure, or nothing";

        /// An implemented closure component in no distribution, while the
        /// workspace declares at least one (rsdl §3.3, §16.1). Error. Raised by
        /// the rsdl distribution check.
        RSDL_904 = "RSDL-904", Error,
            "an implemented closure component in no distribution, while the workspace declares at \
             least one";

        /// A component listed by two distributions (rsdl §3.3, §16.1). Error.
        /// Raised by the rsdl distribution check.
        RSDL_905 = "RSDL-905", Error,
            "a component listed by two distributions";

        /// A name listed twice in one distribution body (rsdl §3.3, §16.1).
        /// Error. Raised by the rsdl distribution check.
        RSDL_906 = "RSDL-906", Error,
            "a name listed twice in one distribution body";

        /// An `external` component listed by a distribution (rsdl §3.3, §16.1).
        /// Error. Raised by the rsdl distribution check.
        RSDL_907 = "RSDL-907", Error,
            "an `external` component listed by a distribution";

        /// A `tier` value other than `PLATFORM` or `APPLICATION` (rsdl §5,
        /// §16.1). Error. Raised by the rsdl attribute check.
        RSDL_908 = "RSDL-908", Error,
            "`tier` value other than `PLATFORM` or `APPLICATION`";
    }

    /// The manifest catalogue (ADR-0007 decision 2): the manifest `0xx` codes the
    /// `ridl.toml` parser and the package loader emit, and the
    /// distribution `1xx` codes the import materializer emits — except
    /// `MANI-105` and `MANI-106`, which the loader raises when it reads a
    /// materialized remote unit. Listed here
    /// even for `MANI-004`, whose emission site is the loader rather than the
    /// standalone parser, so the error index has one authoritative source.
    MANI_CATALOG {
        /// The `ridl.toml` text is not valid TOML.
        MANI_001 = "MANI-001", Error,
            "invalid manifest TOML";

        /// The manifest declares both `[package]` and `[workspace]`; the two modes
        /// are mutually exclusive (ADR-0002 §4).
        MANI_002 = "MANI-002", Error,
            "manifest declares both `[package]` and `[workspace]`";

        /// The manifest declares neither `[package]` nor `[workspace]` (ADR-0002 §4).
        MANI_003 = "MANI-003", Error,
            "manifest declares neither `[package]` nor `[workspace]`";

        /// A workspace member's own manifest declares `[workspace]`; nested
        /// workspaces are forbidden (ADR-0002 §4). Defined here, but emitted by the
        /// package loader when a member manifest is read — a single
        /// manifest parsed in isolation cannot know it is a member.
        MANI_004 = "MANI-004", Error,
            "nested workspace: a member manifest declares `[workspace]`";

        /// An unrecognized key in the manifest or one of its sections (warning).
        MANI_005 = "MANI-005", Warning,
            "unknown manifest key", lint = "unknown-manifest-key";

        /// The package name is not lowercase dot-separated segments (each
        /// `[a-z][a-z0-9]*`), or its first segment is a Windows device name
        /// (ADR-0002 §1).
        MANI_006 = "MANI-006", Error,
            "invalid package name";

        /// An `[imports]` value is not a valid import URL.
        MANI_007 = "MANI-007", Error,
            "invalid import URL";

        /// A workspace member directory is missing or has no `ridl.toml`. Emitted
        /// by the package loader, which is where member paths are resolved
        /// against the filesystem.
        MANI_008 = "MANI-008", Error,
            "workspace member directory has no `ridl.toml`";

        /// A manifest `[defaults].timing`, `[defaults].command_timing` or
        /// `[defaults].query_timing` value is not a valid range (ridl §9.1,
        /// §9.3, ADR-0008 decision 13); the message names the key. The
        /// manifest parser stores the raw strings unparsed — `ridl-core`
        /// cannot depend on `ridl-sem` — so the checker parses them and emits
        /// this code.
        MANI_009 = "MANI-009", Error,
            "invalid `[defaults]` timing value";

        /// A `[lints]` entry whose key is not a registered lint name, or whose
        /// value is not one of the level strings `allow`, `info`, `warn` and
        /// `deny`; also a `lints` key that is not a table (ADR-0024
        /// decision 11). The entry is ignored and the check goes on.
        MANI_010 = "MANI-010", Warning,
            "`[lints]` entry names no lint, or its value is not a level", lint = "unknown-lint";

        /// The file named by `[codegen] header-file` cannot be used: it cannot
        /// be read (it does not exist, or an I/O error occurred), its text is
        /// not UTF-8, or it contains a control character: any character for which
        /// `char::is_control` holds (C0, DEL and C1) other than a tab and a line
        /// break, or U+2028 or U+2029. The message names the resolved path.
        MANI_011 = "MANI-011", Error,
            "`[codegen] header-file` cannot be read or holds a control character";

        /// A workspace member's manifest sets `[codegen] header-file`. Only the
        /// workspace root's manifest, or a standalone package's manifest, may
        /// set it.
        MANI_012 = "MANI-012", Error,
            "`[codegen] header-file` is set in a workspace member";

        /// A `ridl.toml` sits in a subdirectory of a unit's directory tree. A
        /// unit holds one manifest; the nested directory is not loaded as part
        /// of the unit.
        MANI_013 = "MANI-013", Error,
            "nested manifest — a `ridl.toml` inside a unit's directory tree";

        /// Two units declare the same source package. A source package belongs
        /// to one unit; the second declaration is not loaded.
        MANI_014 = "MANI-014", Error,
            "a source package is declared by two units";

        /// `[backend.<name>] encodings` is malformed: `backend` or
        /// `[backend.<name>]` is not a table, `encodings` is not an array of
        /// strings, an element is not one of `flatbuffers`, `proto3` and
        /// `podbuf`, or an element repeats. The message names the offending
        /// value and lists the known names. A `wasm`, `codec`, `transcode` or
        /// `nested-members` that is not a boolean is MANI-015 too, and its
        /// message names the value. So is a `[limits]`
        /// value that is not a table where a table is expected, or not an
        /// integer of 0 or more where a limit is expected.
        MANI_015 = "MANI-015", Error,
            "a `[backend.<name>]` value has the wrong shape: `encodings` is not an array of known, distinct encoding names, `wasm`, `codec`, `transcode` or `nested-members` is not a boolean, or a `[limits]` value is not a non-negative integer or a table";

        /// A workspace member's manifest holds a `backend` key or a
        /// `[backend.<name>]` table. Only the workspace root's manifest, or a
        /// standalone package's manifest, may hold one.
        MANI_016 = "MANI-016", Error,
            "`[backend.<name>]` is set in a workspace member";

        /// In workspace mode, a `members` entry names `vendor` or a path
        /// under it. `<manifest root>/vendor/` holds the remote units
        /// `ridl vendor` writes and is never a member (ADR-0002 §7). The
        /// entry is not loaded.
        MANI_017 = "MANI-017", Error,
            "a workspace member is `vendor` or a path under it";

        /// In standalone mode, a `.typl`, `.ridl` or `.rsdl` file under the
        /// root's `vendor/` is not loaded: the directory is reserved for the
        /// remote units `ridl vendor` writes (ADR-0002 §7). A file under
        /// `vendor/<key>/`, for a key of the consumer's `[imports]`, belongs
        /// to that remote unit and is not reported. One warning per other
        /// file, in path order.
        MANI_018 = "MANI-018", Warning,
            "a source file under the root's `vendor/` is not loaded", lint = "vendor-source-not-loaded";

        /// A `[backend.<name>]` table sets `codec = true`, and the Rust `wasm`
        /// module the codec runs on cannot be built: `[backend.rust]` writes
        /// `wasm = false`, or the manifest has no `[backend.rust]` table. A
        /// `rust` table with no `wasm` key has the module implied. Reported on
        /// the `codec` value.
        MANI_019 = "MANI-019", Error,
            "a backend table sets `codec = true` without a Rust wasm codec to run on";

        /// A `[backend.<name>]` table sets `transcode = true` and lists fewer
        /// than two encodings, so there is no pair of encodings to convert
        /// between. Reported on the `transcode` value. A name that is unknown,
        /// repeated or not a string is still counted, and is also reported as
        /// MANI-015; a table with one such name and no other name gets
        /// MANI-020 as well.
        MANI_020 = "MANI-020", Error,
            "a backend table sets `transcode = true` with fewer than two encodings";

        /// A `[limits.kind]` key is not one of `signal`, `fixed`, `event`,
        /// `command` and `query`. Reported on the key; the entry is dropped.
        MANI_021 = "MANI-021", Error,
            "unknown kind in `[limits.kind]`";

        /// A `[limits]` value is above what its entry may give: a
        /// `[limits.kind]` entry above the default ceiling of its kind (3,840
        /// bytes for `signal` and `event`, 16,128 for `command` and `query`,
        /// 65,280 for `fixed`), or `default` or a `[limits.interaction]` entry
        /// above 65,280 bytes (ADR-0030 decisions 12 and 18). Reported on the
        /// value; the entry is dropped. A value that is not an integer from 0
        /// up is MANI-015.
        MANI_022 = "MANI-022", Error,
            "payload limit above what its entry may give";

        /// Two directories of one unit give the same source package name, for
        /// example `a.b/` and `a/b/` (ADR-0002 §1). Reported on the unit's
        /// `[package] name`; the directory reached second in the walk, which
        /// visits directories in name order, is not loaded.
        MANI_023 = "MANI-023", Error,
            "two directories of one unit give the same package name";
        /// A root release pin has the wrong type or grammar.
        MANI_024 = "MANI-024", Error, "invalid `ridl-version`: expected MAJOR.MINOR.PATCH";
        /// A root release pin predates pin support.
        MANI_025 = "MANI-025", Error, "`ridl-version` is below the minimum pinnable release";
        /// The running release cannot answer for the pinned workspace.
        MANI_026 = "MANI-026", Error, "running release is incompatible with `ridl-version`";
        /// Only the root manifest can pin the workspace release.
        MANI_027 = "MANI-027", Warning, "`ridl-version` in a member manifest is ignored", lint = "member-ridl-version";


        /// A remote import could not be fetched (network failure, a non-2xx HTTP
        /// status, or a value that is not a fetchable `http(s)` URL).
        MANI_101 = "MANI-101", Error,
            "remote import fetch failed";

        /// Fetched content hashes to a value that does not match the SHA-256 the
        /// lockfile pins for the same URL (ADR-0002 §7).
        MANI_102 = "MANI-102", Error,
            "fetched content hash does not match the lockfile";

        /// `--frozen` was requested but the lockfile has no entry for a remote
        /// import; a frozen build never regenerates the lockfile (ADR-0002 §7).
        /// `ridl vendor --check` raises it too: with no entry, it cannot
        /// verify the unit's directory in `vendor/`.
        MANI_103 = "MANI-103", Error,
            "`--frozen` or `ridl vendor --check`: no lockfile entry for a remote import";

        /// `--frozen` was requested and a lockfile-pinned import is not present in
        /// the cache; a frozen build never fetches (ADR-0002 §7).
        MANI_104 = "MANI-104", Error,
            "`--frozen`: a lockfile-pinned import is not cached";

        /// A remote unit's tree holds no `ridl.toml` at its top level, the
        /// manifest is a `[workspace]` manifest, or its `[package] name` is
        /// not the `[imports]` key that names its URL (ADR-0002 §5).
        MANI_105 = "MANI-105", Error,
            "a remote unit has no top-level `[package]` manifest, or its name is not the `[imports]` key";

        /// A key of a remote unit's `[imports]` is not a key of the
        /// consumer's `[imports]`; the consumer lists every remote unit the
        /// build needs (ADR-0002 §5).
        MANI_106 = "MANI-106", Error,
            "a remote unit imports a key the consumer's `[imports]` does not name";

        /// The tree of a remote unit does not hash to the `tree` its
        /// `ridl.lock` entry pins, or holds a file that is not a regular file
        /// (ADR-0002 §7).
        MANI_107 = "MANI-107", Error,
            "a remote unit's tree does not match the `tree` hash in `ridl.lock`";

        /// `--frozen` was requested and the `ridl.lock` entry has no `tree`;
        /// a frozen run never rewrites the lockfile (ADR-0002 §7).
        /// `ridl vendor --check` raises it too: with no `tree`, it cannot
        /// verify the unit's directory in `vendor/`.
        MANI_108 = "MANI-108", Error,
            "`--frozen` or `ridl vendor --check`: a `ridl.lock` entry has no `tree` hash";

        /// `ridl vendor --check`: an imported unit has no directory under
        /// `<manifest root>/vendor/` (ADR-0002 §7).
        MANI_109 = "MANI-109", Error,
            "an imported unit has no directory in `vendor/`";

        /// `ridl vendor --check`: `vendor/` holds a directory that no
        /// `[imports]` key names (ADR-0002 §7), which `ridl vendor` removes
        /// whether or not it wrote it. A file, a symbolic link and a hidden
        /// entry are not reported, and `ridl vendor` leaves them alone.
        MANI_110 = "MANI-110", Error,
            "`vendor/` holds a directory that no `[imports]` key names";
    }
}

/// A diagnostic's severity. Warnings and info diagnostics arrive with later
/// passes; the codes of the first pipeline are all [`Error`](Severity::Error).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub enum Severity {
    Error,
    Warning,
    Info,
}

/// An interned file id, issued by [`SourceMap::file_id`]. It indexes the file's
/// path and text inside the [`SourceMap`], which the renderer reads to draw the
/// source snippet.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize)]
#[serde(transparent)]
pub struct FileId(u32);

impl FileId {
    /// A sentinel id for a diagnostic that is not tied to any source file. The
    /// lockfile, cache, and fetch diagnostics (MANI-1xx) concern a URL rather
    /// than a byte span, so they carry this id; [`render`](render()) draws them as a bare
    /// coded message with no source snippet. No [`SourceMap`] ever issues it.
    pub const DETACHED: FileId = FileId(u32::MAX);
}

/// A source location: a byte range inside a specific file. The range is a
/// `rowan::TextRange` — the same coordinate space parse and semantic passes work
/// in — so an offset never has to be translated on the way into a diagnostic.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub struct Span {
    pub file: FileId,
    #[serde(serialize_with = "serialize_text_range")]
    pub range: TextRange,
}

/// Serializes a `rowan::TextRange` as `{ "start": u32, "end": u32 }`, keeping
/// the byte offsets readable and exact in JSON snapshots.
fn serialize_text_range<S: Serializer>(
    range: &TextRange,
    serializer: S,
) -> Result<S::Ok, S::Error> {
    use serde::ser::SerializeStruct;
    let mut state = serializer.serialize_struct("TextRange", 2)?;
    state.serialize_field("start", &u32::from(range.start()))?;
    state.serialize_field("end", &u32::from(range.end()))?;
    state.end()
}

/// A secondary annotation: a span with a message, drawn under the source
/// alongside the primary span.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Label {
    pub span: Span,
    pub message: String,
}

/// A suggested edit: replace the text at `span` with `replacement`. `label`
/// describes the fix for a human. Rendered as a note under the diagnostic; a
/// later LSP task maps it to a code action.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct FixIt {
    pub span: Span,
    pub replacement: String,
    pub label: String,
}

/// One coded diagnostic. `primary` is the main span the message points at;
/// `labels` are secondary annotations; `fixits` are suggested edits.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Diagnostic {
    pub code: DiagCode,
    pub severity: Severity,
    pub message: String,
    pub primary: Span,
    pub labels: Vec<Label>,
    pub fixits: Vec<FixIt>,
}

/// The path and text of one interned file.
#[derive(Debug)]
struct SourceEntry {
    path: String,
    text: String,
    lines: LineIndex,
}

/// The file table the renderer reads: it maps every [`FileId`] to the path and
/// text a diagnostic's spans point into. Ids are interned by path, so asking for
/// the same path twice returns the same id.
#[derive(Debug, Default)]
pub struct SourceMap {
    files: Vec<SourceEntry>,
}

impl SourceMap {
    /// An empty source map.
    pub fn new() -> Self {
        Self::default()
    }

    /// The [`FileId`] for `path`, interning `path` and `text` on first sight.
    /// A pass holding a file's path and text calls this to stamp its spans.
    pub fn file_id(&mut self, path: &str, text: &str) -> FileId {
        if let Some(index) = self.files.iter().position(|entry| entry.path == path) {
            return FileId(index as u32);
        }
        let id = FileId(self.files.len() as u32);
        self.files.push(SourceEntry {
            path: path.to_string(),
            text: text.to_string(),
            lines: LineIndex::new(text),
        });
        id
    }

    /// The [`FileId`] already interned for `path`, or `None` when the map has
    /// not seen `path`. Unlike [`file_id`](Self::file_id) it takes `&self` and
    /// interns nothing, so a reader of a finished map can reach
    /// [`line_col`](Self::line_col) from a path.
    pub fn id_of(&self, path: &str) -> Option<FileId> {
        self.files
            .iter()
            .position(|entry| entry.path == path)
            .map(|index| FileId(index as u32))
    }

    /// The path an interned [`FileId`] stands for, or `None` for an id this map
    /// never issued (including [`FileId::DETACHED`]). This is the reverse of
    /// [`file_id`](Self::file_id): a caller holding a diagnostic's `FileId` reads
    /// back the file it points at without probing candidate paths.
    pub fn path(&self, id: FileId) -> Option<&str> {
        self.files
            .get(id.0 as usize)
            .map(|entry| entry.path.as_str())
    }

    /// The text an interned [`FileId`] stands for, or `None` for an id this map
    /// never issued (including [`FileId::DETACHED`]).
    pub fn text(&self, id: FileId) -> Option<&str> {
        self.files
            .get(id.0 as usize)
            .map(|entry| entry.text.as_str())
    }

    /// The line and column of byte `offset` in the file `id` stands for, by
    /// the rule of [`line_col`], or `None` for an id this map never issued.
    /// The map scans each file's line breaks once, when it interns the file,
    /// so a lookup costs a binary search over the lines instead of a scan of
    /// the text before the offset.
    pub fn line_col(&self, id: FileId, offset: TextSize) -> Option<LineCol> {
        let entry = self.files.get(id.0 as usize)?;
        Some(entry.lines.line_col(&entry.text, offset))
    }
}

/// A 1-based line and column. The column counts Unicode scalar values — Rust
/// `char`s — not UTF-8 bytes and not the UTF-16 code units LSP positions use.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub struct LineCol {
    pub line: u32,
    pub column: u32,
}

/// The line and column of a byte `offset` into `text`. An offset past the end
/// of the text, or inside a multi-byte character, is moved back to the nearest
/// character boundary at or before it.
///
/// A line ends at an LF, a CRLF pair or a lone CR, the line-break rule of the
/// language server's line index. A CRLF pair is one line break, and its CR is
/// counted as a column of the line it ends.
pub fn line_col(text: &str, offset: TextSize) -> LineCol {
    LineIndex::new(text).line_col(text, offset)
}

/// The byte offset at which each line of one text starts, under the rule of
/// [`line_col`]. Building it scans the text once; each lookup is a binary
/// search.
#[derive(Debug)]
struct LineIndex {
    starts: Vec<usize>,
}

impl LineIndex {
    fn new(text: &str) -> Self {
        let bytes = text.as_bytes();
        let mut starts = vec![0];
        starts.extend(
            (0..bytes.len())
                .filter(|&at| ends_line(bytes, at))
                .map(|at| at + 1),
        );
        Self { starts }
    }

    /// The line and column of `offset` in `text`, the text this index was built
    /// from, clamped as [`line_col`] describes.
    fn line_col(&self, text: &str, offset: TextSize) -> LineCol {
        let mut offset = usize::from(offset).min(text.len());
        while !text.is_char_boundary(offset) {
            offset -= 1;
        }
        // The last line that starts at or before `offset`.
        let line = self.starts.partition_point(|&start| start <= offset) - 1;
        let column = text[self.starts[line]..offset].chars().count() as u32 + 1;
        LineCol {
            line: line as u32 + 1,
            column,
        }
    }
}

/// Whether the byte at `at` ends a line: an LF, or a CR that is not followed by
/// an LF. In a CRLF pair the LF ends the line.
pub(crate) fn ends_line(bytes: &[u8], at: usize) -> bool {
    match bytes[at] {
        b'\n' => true,
        b'\r' => bytes.get(at + 1) != Some(&b'\n'),
        _ => false,
    }
}

/// The lines of `text` under the rule of [`line_col`]: a line ends at an LF, a
/// CRLF pair or a lone CR. The line break is not part of the line, except that
/// a CRLF pair leaves its CR at the end of the line it ends, so a caller that
/// wants the text alone trims it. Every separator is one byte, so a caller that
/// tracks byte offsets advances by `line.len() + 1` for each line but the last.
///
/// A trailing line break yields a final empty line, as [`str::split`] does.
pub fn lines(text: &str) -> impl Iterator<Item = &str> {
    let bytes = text.as_bytes();
    let mut start = 0usize;
    let mut at = 0usize;
    std::iter::from_fn(move || {
        if start > bytes.len() {
            return None;
        }
        while at < bytes.len() {
            if ends_line(bytes, at) {
                let line = &text[start..at];
                start = at + 1;
                at = start;
                return Some(line);
            }
            at += 1;
        }
        let line = &text[start..];
        start = bytes.len() + 1;
        Some(line)
    })
}

/// Whether `text` ends with a line break: an LF, or a CR that ends the text.
/// The counterpart of [`lines`] for a caller that only asks whether the text
/// before a token ended its line.
pub fn ends_with_line_break(text: &str) -> bool {
    text.ends_with('\n') || text.ends_with('\r')
}

/// The byte index just after the last line break of `text`, or `None` when
/// `text` holds none. The counterpart of `text.rfind('\n').map(|i| i + 1)` for
/// the line-break rule of [`lines`].
pub fn after_last_line_break(text: &str) -> Option<usize> {
    let bytes = text.as_bytes();
    (0..bytes.len())
        .rev()
        .find(|at| ends_line(bytes, *at))
        .map(|at| at + 1)
}

/// The number of line breaks in `text`, under the rule of [`lines`].
pub fn count_line_breaks(text: &str) -> usize {
    let bytes = text.as_bytes();
    (0..bytes.len()).filter(|at| ends_line(bytes, *at)).count()
}

/// The line ending `text` uses, for a fix-it that rebuilds the lines of a
/// comment: `\r\n` when the text holds a CRLF pair, `\r` when it holds a lone
/// CR and no pair, and `\n` otherwise.
pub fn line_ending_of(text: &str) -> &'static str {
    if text.contains("\r\n") {
        "\r\n"
    } else if text.contains('\r') {
        "\r"
    } else {
        "\n"
    }
}

/// A span in the JSON diagnostic contract: the file's path as registered in the
/// [`SourceMap`] and 1-based start and end positions. `end` is exclusive: the
/// position one past the last character in the span, not the position of the
/// last character itself.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct JsonSpan {
    pub path: String,
    pub start: LineCol,
    pub end: LineCol,
}

/// A fix-it in the JSON diagnostic contract, verbatim from the compiler.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct JsonFixIt {
    pub label: String,
    pub replacement: String,
    pub span: JsonSpan,
}

/// A label in the JSON diagnostic contract, verbatim from the compiler.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct JsonLabel {
    pub message: String,
    pub span: JsonSpan,
}

/// One diagnostic in the JSON contract `ridl check --format json` and the MCP
/// `ridl_check` tool emit. This is the first agent-facing diagnostic contract
/// (ADR-0005 §7): a change to its shape is a change to an external contract.
/// `code` passes the diagnostic's [`DiagCode`] through verbatim, including the
/// empty string a diagnostic with no assigned catalogue code carries; the
/// field is always present, never omitted. `labels` passes the diagnostic's
/// secondary annotations through verbatim, in the order the diagnostic holds
/// them; the array is always present, empty when the diagnostic carries none.
/// `lint` is the lint name of the code (docs/book/cli-reference.md), present
/// when the code has one and omitted otherwise; `severity` is the effective
/// one after the `[lints]` levels are applied.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct JsonDiagnostic {
    pub code: String,
    pub severity: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub lint: Option<String>,
    pub message: String,
    pub span: JsonSpan,
    pub labels: Vec<JsonLabel>,
    pub fixes: Vec<JsonFixIt>,
}

fn json_span(span: Span, sources: &SourceMap) -> JsonSpan {
    let path = sources.path(span.file).unwrap_or("").to_string();
    let at = |offset| {
        sources
            .line_col(span.file, offset)
            .unwrap_or_else(|| line_col("", offset))
    };
    JsonSpan {
        path,
        start: at(span.range.start()),
        end: at(span.range.end()),
    }
}

fn severity_name(severity: Severity) -> &'static str {
    match severity {
        Severity::Error => "error",
        Severity::Warning => "warning",
        Severity::Info => "info",
    }
}

/// Projects `diagnostics` onto the JSON contract, resolving every span through
/// `sources`.
pub fn to_json(diagnostics: &[Diagnostic], sources: &SourceMap) -> Vec<JsonDiagnostic> {
    diagnostics
        .iter()
        .map(|diagnostic| JsonDiagnostic {
            code: diagnostic.code.0.to_string(),
            severity: severity_name(diagnostic.severity).to_string(),
            lint: crate::lint::lint_of(diagnostic.code)
                .and_then(|entry| entry.lint)
                .map(str::to_string),
            message: diagnostic.message.clone(),
            span: json_span(diagnostic.primary, sources),
            labels: diagnostic
                .labels
                .iter()
                .map(|label| JsonLabel {
                    message: label.message.clone(),
                    span: json_span(label.span, sources),
                })
                .collect(),
            fixes: diagnostic
                .fixits
                .iter()
                .map(|fixit| JsonFixIt {
                    label: fixit.label.clone(),
                    replacement: fixit.replacement.clone(),
                    span: json_span(fixit.span, sources),
                })
                .collect(),
        })
        .collect()
}

/// Remaps per-package diagnostics onto a renderer's [`SourceMap`] ids.
///
/// The package-scoped passes (`resolve_package`, `check_package` in
/// `ridl-sem`) stamp their spans with a [`FileId`] that indexes the package's
/// `files` **in order** — they run inside salsa queries and cannot share the
/// caller's [`SourceMap`]. A renderer first interns each package file into its
/// own map (collecting the issued ids in the same file order), then calls this
/// to rewrite every span onto those ids. [`FileId::DETACHED`] spans and any
/// index past `render_ids` are left untouched.
pub fn remap_diagnostics(
    diagnostics: impl IntoIterator<Item = Diagnostic>,
    render_ids: &[FileId],
) -> Vec<Diagnostic> {
    let remap_file =
        |file: FileId| -> FileId { render_ids.get(file.0 as usize).copied().unwrap_or(file) };
    diagnostics
        .into_iter()
        .map(|mut diagnostic| {
            diagnostic.primary.file = remap_file(diagnostic.primary.file);
            for label in &mut diagnostic.labels {
                label.span.file = remap_file(label.span.file);
            }
            for fixit in &mut diagnostic.fixits {
                fixit.span.file = remap_file(fixit.span.file);
            }
            diagnostic
        })
        .collect()
}

/// One row of a diagnostic catalogue: a code, its default severity, and a short
/// human summary. The catalogue is the static SSOT the error index reads;
/// the per-diagnostic [`Severity`] a pass emits is set independently.
#[derive(Debug, Clone, Copy)]
pub struct CatalogEntry {
    pub code: DiagCode,
    pub severity: Severity,
    pub summary: &'static str,
    /// The lint name, present exactly when `severity` is Warning or Info
    /// (ADR-0024 decision 1). The catalogue severity is the lint's default
    /// level, unless `allow_by_default` is set. A released name is never
    /// renamed or reused.
    pub lint: Option<&'static str>,
    /// Whether the lint's default level is `allow` rather than the level of
    /// its severity (ADR-0024 decision 1). Only a lint row sets it.
    pub allow_by_default: bool,
}

/// Polishes a raw parser message into the house diagnostic style —
/// description-first, with backticked names (fixes issue #102). Most parser
/// messages are already house-style and pass through unchanged; the parser's
/// `expect` path emits a `Debug`-shaped token name (`expected RBracket`), which
/// this maps to a backticked glyph (`` expected `]` ``).
///
/// Keeping the raw parser message as the input leaves `ridl-syntax` and its
/// tests untouched — they assert on codes and ranges, not message text — while
/// the rendered diagnostics still read in one consistent style.
pub fn house_style_message(raw: &str) -> String {
    if let Some(token) = raw.strip_prefix("expected ")
        && let Some(glyph) = punctuation_glyph(token)
    {
        return format!("expected {glyph}");
    }
    raw.to_string()
}

/// The backticked glyph for a punctuation or operator `SyntaxKind` `Debug`
/// name, or `None` when the name is not a known single-glyph token. Covers every
/// kind the parser can name in a FORM-101 `expected` message, so the mapping
/// stays correct if new `expect` call sites are added — an invariant the
/// `every_expectable_token_has_a_glyph` test enforces against the parser source.
fn punctuation_glyph(debug_name: &str) -> Option<&'static str> {
    Some(match debug_name {
        "Colon" => "`:`",
        "Eq" => "`=`",
        "Semicolon" => "`;`",
        "Comma" => "`,`",
        "LBracket" => "`[`",
        "RBracket" => "`]`",
        "LBrace" => "`{`",
        "RBrace" => "`}`",
        "LParen" => "`(`",
        "RParen" => "`)`",
        "DotDot" => "`..`",
        "Dot" => "`.`",
        "Question" => "`?`",
        "At" => "`@`",
        "Pipe" => "`|`",
        // `>` closes a stream type `<T>` (ridl reference §12), which is the
        // one operator token the parser reaches through `expect`.
        "Gt" => "`>`",
        _ => return None,
    })
}

impl SourceMap {
    /// The interned files, in id order — the renderer replays them into a
    /// `codespan_reporting` file table so `FileId(i)` lines up with codespan id
    /// `i`.
    pub fn iter_files(&self) -> impl Iterator<Item = (&str, &str)> {
        self.files
            .iter()
            .map(|entry| (entry.path.as_str(), entry.text.as_str()))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn source_map_interns_by_path() {
        let mut map = SourceMap::new();
        let a = map.file_id("a.typl", "type A: m");
        let b = map.file_id("b.typl", "type B: s");
        let a_again = map.file_id("a.typl", "type A: m");
        assert_ne!(a, b, "distinct paths get distinct ids");
        assert_eq!(a, a_again, "the same path interns to the same id");
    }

    #[test]
    fn source_map_path_reverses_file_id() {
        let mut map = SourceMap::new();
        let a = map.file_id("a.typl", "type A: m");
        let b = map.file_id("b.typl", "type B: s");
        assert_eq!(map.path(a), Some("a.typl"));
        assert_eq!(map.path(b), Some("b.typl"));
        assert_eq!(
            map.path(FileId::DETACHED),
            None,
            "a detached id has no path"
        );
        assert_eq!(
            map.path(FileId(2)),
            None,
            "an id the map never issued has no path",
        );
    }

    #[test]
    fn remap_diagnostics_rewrites_package_relative_ids() {
        // A render map that already interned an unrelated file, so the render
        // ids do not coincide with the package-relative indices.
        let mut render = SourceMap::new();
        let _other = render.file_id("other.typl", "");
        let a = render.file_id("pkg/a.typl", "type A: m");
        let b = render.file_id("pkg/b.typl", "type B: s");
        let render_ids = vec![a, b];

        let span = |file: FileId| Span {
            file,
            range: TextRange::default(),
        };
        let diagnostic = |file: FileId| Diagnostic {
            code: DiagCode::TYPL_009,
            severity: Severity::Error,
            message: "duplicate declaration of `X`".to_string(),
            primary: span(file),
            labels: vec![Label {
                span: span(file),
                message: "first declared here".to_string(),
            }],
            fixits: Vec::new(),
        };

        // Package-relative ids 0 and 1, plus a detached diagnostic.
        let mut pass_map = SourceMap::new();
        let pkg_a = pass_map.file_id("pkg/a.typl", "type A: m");
        let pkg_b = pass_map.file_id("pkg/b.typl", "type B: s");
        let remapped = remap_diagnostics(
            vec![
                diagnostic(pkg_a),
                diagnostic(pkg_b),
                diagnostic(FileId::DETACHED),
            ],
            &render_ids,
        );

        assert_eq!(remapped[0].primary.file, a);
        assert_eq!(remapped[0].labels[0].span.file, a);
        assert_eq!(remapped[1].primary.file, b);
        assert_eq!(
            remapped[2].primary.file,
            FileId::DETACHED,
            "a detached diagnostic stays detached",
        );
    }

    /// The rendered text for every `SyntaxKind` the parser hands to `expect`.
    ///
    /// One row per kind in the reachable set the
    /// `every_expectable_token_has_a_glyph` test derives, so a wrong glyph is
    /// caught here and a missing one is caught there.
    #[test]
    fn house_style_rewrites_debug_token_names() {
        assert_eq!(house_style_message("expected RBracket"), "expected `]`");
        assert_eq!(house_style_message("expected Colon"), "expected `:`");
        assert_eq!(house_style_message("expected Eq"), "expected `=`");
        assert_eq!(house_style_message("expected Semicolon"), "expected `;`");
        assert_eq!(house_style_message("expected RParen"), "expected `)`");
        assert_eq!(house_style_message("expected DotDot"), "expected `..`");
        // Reached since stream types landed: `query a(): <Speed` with no `>`.
        assert_eq!(house_style_message("expected Gt"), "expected `>`");
    }

    /// Every `SyntaxKind` the parser hands to `expect` has a glyph.
    ///
    /// `expect` is the one call site in the workspace that formats a
    /// `SyntaxKind` `Debug` name into a diagnostic message, and every caller of
    /// [`house_style_message`] feeds it a parser message, so the set of kinds
    /// that can reach [`punctuation_glyph`] is exactly the set of literal
    /// arguments `expect` is called with. A kind outside the table renders as
    /// its raw `Debug` name — `expected Gt` reached users this way, because
    /// stream types added an `expect(SyntaxKind::Gt)` call site and nothing
    /// tied the two files together.
    ///
    /// The first assertion pins that single-producer premise, and pins it
    /// **workspace-wide**: a second `Debug`-shaped emitter anywhere would widen
    /// the reachable set past what the scan below reads, so it has to fail
    /// rather than pass silently. Reading only the parser would leave the
    /// premise's own scope unchecked — the same shape of gap as the one this
    /// test exists to close.
    #[test]
    fn every_expectable_token_has_a_glyph() {
        const CALL: &str = ".expect(SyntaxKind::";

        let root = workspace_root();
        let mut sources = Vec::new();
        collect_rust_sources(&root, &mut sources);
        assert!(
            sources.len() >= 60,
            "the walk found only {} `.rs` files under {} — it is not reaching \
             the workspace",
            sources.len(),
            root.display(),
        );

        let parser = root.join("crates/ridl-syntax/src/parser.rs");
        let emitters: Vec<String> = sources
            .iter()
            .filter(|path| {
                let text = std::fs::read_to_string(path)
                    .unwrap_or_else(|err| panic!("cannot read {}: {err}", path.display()));
                let stripped = strip_line_comments(&text);
                stripped
                    .match_indices(r#""expected {"#)
                    .any(|(at, matched)| is_whole_debug_message(&stripped[at + matched.len()..]))
            })
            .map(|path| path.display().to_string())
            .collect();
        assert_eq!(
            emitters,
            vec![parser.display().to_string()],
            "the workspace no longer has exactly one message that is a \
             `Debug`-formatted token name and nothing else, so the reachable \
             kinds are no longer just `expect`'s arguments in the parser. Either \
             route the new emitter through `expect`, or widen the scan below to \
             read its argument too",
        );

        let text = std::fs::read_to_string(&parser)
            .unwrap_or_else(|err| panic!("cannot read {}: {err}", parser.display()));
        let despaced: String = strip_line_comments(&text)
            .chars()
            .filter(|c| !c.is_whitespace())
            .collect();
        let mut expectable = std::collections::BTreeSet::new();
        for (at, _) in despaced.match_indices(CALL) {
            let rest = &despaced[at + CALL.len()..];
            let end = rest
                .find(')')
                .expect("an `expect` call closes its parenthesis");
            expectable.insert(rest[..end].to_string());
        }

        assert!(
            expectable.len() >= 7,
            "the scan found only {} expectable kinds in {} — it is not reading \
             the call sites",
            expectable.len(),
            parser.display(),
        );
        for kind in &expectable {
            assert!(
                punctuation_glyph(kind).is_some(),
                "the parser can emit `expected {kind}`, which renders the raw \
                 `Debug` name to the user. Add `{kind}` to `punctuation_glyph`.",
            );
        }
    }

    #[test]
    fn house_style_passes_through_already_styled_messages() {
        // Already description-first with backticks — unchanged.
        assert_eq!(house_style_message("expected a name"), "expected a name");
        assert_eq!(house_style_message("unclosed `{`"), "unclosed `{`");
        assert_eq!(
            house_style_message("missing `package` declaration"),
            "missing `package` declaration",
        );
    }

    /// Every catalogue entry is well formed, every catalogue is sorted, and no
    /// code is declared twice.
    ///
    /// This is what is left to check once [`diag_codes!`] produces the
    /// catalogues. Completeness is structural — the constant and its entry come
    /// out of the same line — so the assertions here cover only the properties
    /// the expansion does not fix. There is deliberately no expected list of
    /// codes: comparing a catalogue against a second hand-written list is the
    /// guard this change removed.
    /// A retired code is never declared again (ADR-0008 decision 13): every
    /// number in [`RETIRED_RIDL_CODES`] stays out of the `RIDL-` catalogue.
    #[test]
    fn retired_ridl_codes_are_never_redeclared() {
        for entry in RIDL_CATALOG {
            let code = entry.code.as_str();
            let number: u16 = code
                .strip_prefix("RIDL-")
                .and_then(|digits| digits.parse().ok())
                .unwrap_or_else(|| panic!("`{code}` is not spelled `RIDL-NNN`"));
            assert!(
                !RETIRED_RIDL_CODES.contains(&number),
                "`{code}` is retired and must not be declared again",
            );
        }
    }

    /// A retired lint name is never reused (ADR-0024 decision 7): no row of
    /// any catalogue carries a name in [`RETIRED_LINT_NAMES`].
    #[test]
    fn retired_lint_names_are_never_reused() {
        for (_, catalog) in ALL_CATALOGS {
            for entry in *catalog {
                if let Some(name) = entry.lint {
                    assert!(
                        !RETIRED_LINT_NAMES.contains(&name),
                        "`{}` uses the retired lint name `{name}`",
                        entry.code.as_str(),
                    );
                }
            }
        }
    }

    /// A retired `TYPL-` code is never declared again: every number in
    /// [`RETIRED_TYPL_CODES`] stays out of the `TYPL-` catalogue.
    #[test]
    fn retired_typl_codes_are_never_redeclared() {
        for entry in TYPL_CATALOG {
            let code = entry.code.as_str();
            let number: u16 = code
                .strip_prefix("TYPL-")
                .and_then(|digits| digits.parse().ok())
                .unwrap_or_else(|| panic!("`{code}` is not spelled `TYPL-NNN`"));
            assert!(
                !RETIRED_TYPL_CODES.contains(&number),
                "`{code}` is retired and must not be declared again",
            );
        }
    }

    /// A retired `RSDL-` code is never declared again: every number in
    /// [`RETIRED_RSDL_CODES`] stays out of the `RSDL-` catalogue.
    #[test]
    fn retired_rsdl_codes_are_never_redeclared() {
        for entry in RSDL_CATALOG {
            let code = entry.code.as_str();
            let number: u16 = code
                .strip_prefix("RSDL-")
                .and_then(|digits| digits.parse().ok())
                .unwrap_or_else(|| panic!("`{code}` is not spelled `RSDL-NNN`"));
            assert!(
                !RETIRED_RSDL_CODES.contains(&number),
                "`{code}` is retired and must not be declared again",
            );
        }
    }

    #[test]
    fn catalog_entries_are_well_formed_ordered_and_unique() {
        let mut seen: Vec<&str> = Vec::new();
        for (name, catalog) in ALL_CATALOGS {
            let prefix = name
                .strip_suffix("_CATALOG")
                .unwrap_or_else(|| panic!("`{name}` is not named `<PREFIX>_CATALOG`"));
            let mut previous = "";
            for entry in *catalog {
                let code = entry.code.as_str();
                let (written_prefix, number) = code
                    .split_once('-')
                    .unwrap_or_else(|| panic!("`{code}` is not spelled `PREFIX-NNN`"));
                assert_eq!(
                    written_prefix, prefix,
                    "`{code}` is listed in {name}, which holds the `{prefix}-` namespace",
                );
                assert!(
                    number.len() == 3 && number.bytes().all(|byte| byte.is_ascii_digit()),
                    "`{code}` does not carry a three-digit number",
                );
                assert!(!entry.summary.is_empty(), "`{code}` has an empty summary");
                // Codes in one catalogue share a prefix and a three-digit
                // number, so byte order is numeric order.
                assert!(
                    previous < code,
                    "{name} is out of order: `{previous}` is listed before `{code}`",
                );
                previous = code;
                assert!(
                    !seen.contains(&code),
                    "`{code}` is declared in more than one catalogue",
                );
                seen.push(code);
            }
        }
        // Width. The loops above say nothing if `ALL_CATALOGS` is ever empty.
        // The macro cannot produce an empty one, but a floor makes a vacuous
        // pass unreachable rather than merely unlikely, and codes are never
        // withdrawn (ADR-0007 decision 2), so the bound only gets safer.
        assert!(
            seen.len() >= 90,
            "only {} codes reached the catalogues — the guards below are \
             checking almost nothing",
            seen.len(),
        );
    }

    /// A row may declare `allow` as its default level (ADR-0024 decision 1),
    /// and only a lint row may: an Error row has no level to declare.
    #[test]
    fn allow_by_default_is_only_on_warning_or_info_rows() {
        for entry in ALL_CATALOGS.iter().flat_map(|(_, c)| c.iter()) {
            if entry.allow_by_default {
                assert_ne!(entry.severity, Severity::Error, "{}", entry.code.as_str());
                assert!(entry.lint.is_some(), "{}", entry.code.as_str());
            }
        }
    }

    /// Every Warning and Info row carries a lint name and no Error row does;
    /// each name is lowercase words joined by `-`; no two rows share a name;
    /// and the `(code, name)` pairs are the expected list below, which mirrors
    /// the table in docs/book/lints.md (`book_lints.rs` checks that table).
    #[test]
    fn lint_names_are_present_exactly_on_warnings_and_infos_and_unique() {
        fn is_lint_name(name: &str) -> bool {
            // `^[a-z][a-z0-9]*(-[a-z0-9]+)*$`, checked without a regex crate.
            name.starts_with(|c: char| c.is_ascii_lowercase())
                && name.split('-').all(|word| {
                    !word.is_empty()
                        && word
                            .chars()
                            .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit())
                })
        }

        let mut names = std::collections::BTreeSet::new();
        let mut pairs = std::collections::BTreeSet::new();
        for (_, catalog) in ALL_CATALOGS {
            for entry in *catalog {
                let code = entry.code.as_str();
                match entry.severity {
                    Severity::Error => assert_eq!(
                        entry.lint, None,
                        "`{code}` is an Error and must not have a lint name",
                    ),
                    Severity::Warning | Severity::Info => {
                        let name = entry.lint.unwrap_or_else(|| {
                            panic!("`{code}` is a Warning or Info and has no lint name")
                        });
                        assert!(
                            is_lint_name(name),
                            "`{code}` has the lint name `{name}`, which does not \
                             match `^[a-z][a-z0-9]*(-[a-z0-9]+)*$`",
                        );
                        assert!(
                            names.insert(name),
                            "the lint name `{name}` is used by more than one row",
                        );
                        pairs.insert((code, name));
                    }
                }
            }
        }

        let expected: std::collections::BTreeSet<(&str, &str)> = [
            ("TYPL-007", "unused-import"),
            ("TYPL-008", "unneeded-import-alias"),
            ("TYPL-101", "unbounded-integer"),
            ("TYPL-102", "unbounded-float"),
            ("TYPL-103", "unbounded-length"),
            ("TYPL-115", "no-init-value"),
            ("TYPL-116", "bound-above-transfer"),
            ("TYPL-117", "old-match-keyword"),
            ("TYPL-211", "duplicate-reserved"),
            ("TYPL-222", "inconsistent-unit"),
            ("TYPL-224", "duplicate-shape"),
            ("TYPL-401", "broken-doc-link"),
            ("TYPL-404", "detached-doc-comment"),
            ("TYPL-405", "deprecated-without-reason"),
            ("TYPL-406", "missing-docs"),
            ("TYPL-407", "misplaced-doc-comment"),
            ("TYPL-408", "unknown-doc-tag"),
            ("TYPL-409", "malformed-doc-tag"),
            ("TYPL-410", "doc-comment-style"),
            ("TYPL-411", "unused-lint-directive"),
            ("TYPL-412", "malformed-lint-directive"),
            ("TYPL-413", "open-enum-without-values"),
            ("RIDL-100", "missing-timing"),
            ("RIDL-108", "degenerate-timing-range"),
            ("RIDL-112", "missing-response-bound"),
            ("RIDL-156", "podbuf-padding-order"),
            ("RIDL-304", "error-typed-parameter"),
            ("RIDL-305", "ensure-without-result"),
            ("RIDL-307", "contract-error-name-in-enum"),
            ("RIDL-308", "named-result-union-in-query"),
            ("RIDL-404", "query-named-like-mutation"),
            ("RIDL-405", "shared-error-type"),
            ("RIDL-406", "redeclared-envelope-metadata"),
            ("RIDL-407", "ordinal-changed"),
            ("RIDL-414", "low-cohesion-interface"),
            ("RIDL-416", "lock-in-subdirectory"),
            ("RIDL-417", "unsupported-source-file"),
            ("RSDL-409", "redundant-provider-set"),
            ("RSDL-804", "unclaimed-backend-key"),
            ("RSDL-805", "depth-below-bound"),
            ("RSDL-806", "depth-underivable"),
            ("RSDL-807", "link-encoding-not-emitted"),
            ("RSDL-808", "component-not-attachable"),
            ("MANI-005", "unknown-manifest-key"),
            ("MANI-027", "member-ridl-version"),
            ("MANI-010", "unknown-lint"),
            ("MANI-018", "vendor-source-not-loaded"),
        ]
        .into_iter()
        .collect();
        assert_eq!(
            pairs, expected,
            "the lint names differ from the expected list in this test"
        );
    }

    /// Each constant's name is the code string it expands to, with `-` written
    /// `_`.
    ///
    /// [`diag_codes!`] takes the two side by side — `TYPL_007 = "TYPL-007"` — so
    /// a typo can still pair a name with another code's string, and every
    /// emission through that constant would then render the wrong code.
    /// `CODE_CONSTANT_NAMES` comes out of the same entries, so this compares the
    /// expansion against itself and not against a list someone maintains.
    #[test]
    fn each_constant_name_is_the_code_it_expands_to() {
        for (name, code) in CODE_CONSTANT_NAMES {
            assert_eq!(
                &name.replace('_', "-"),
                code,
                "`DiagCode::{name}` expands to `{code}`",
            );
        }
        assert!(CODE_CONSTANT_NAMES.len() >= 90, "the entry list went empty");
    }

    /// The two namespace-wide severity rules: every FORM code is an error, and
    /// every MANI code is an error but the unknown-key, unknown-lint and
    /// vendor-source-not-loaded warnings.
    ///
    /// Neither rule enumerates codes, so neither is a shadow list — one states a
    /// property of a whole namespace, the other adds three named exceptions.
    /// TYPL and RIDL have no such rule: their severities are per-code, set by
    /// the reference §16 tables, and writing them out here would rebuild exactly
    /// the second list this change removed. A wrong severity on a TYPL or RIDL
    /// entry is not caught by anything in this module.
    #[test]
    fn form_and_mani_severities_follow_their_namespace_rule() {
        for entry in FORM_CATALOG {
            assert_eq!(
                entry.severity,
                Severity::Error,
                "every FORM code is an error, but {} is not",
                entry.code.as_str(),
            );
        }
        for entry in MANI_CATALOG {
            let expected = if entry.code == DiagCode::MANI_005
                || entry.code == DiagCode::MANI_010
                || entry.code == DiagCode::MANI_018
                || entry.code == DiagCode::MANI_027
            {
                Severity::Warning
            } else {
                Severity::Error
            };
            assert_eq!(
                entry.severity,
                expected,
                "unexpected severity for {}",
                entry.code.as_str(),
            );
        }
    }

    /// Every `"PREFIX-NNN"` string literal in the workspace's Rust sources names
    /// a catalogued code.
    ///
    /// This is the half [`diag_codes!`] cannot reach, and it is not a handful of
    /// call sites that forgot to use the type — it is a layering fact.
    /// `crates/ridl-syntax` cannot reference [`DiagCode`] at all: `ridl-core`
    /// depends on `ridl-syntax`, so the edge cannot run the other way, and
    /// `SyntaxError::code` is a `&'static str` by construction. Every code the
    /// lexer and parser emit is therefore a bare string literal — 11 distinct
    /// codes across 74 call sites when this guard was written. Five of them have
    /// no `DiagCode::` reference anywhere and their constants are dead
    /// declarations (FORM-005, FORM-104, FORM-105, RIDL-403, TYPL-304); TYPL-303
    /// had no constant at all until this change added one. Repairing that means
    /// moving the codes somewhere both crates can see, which is its own change
    /// (issue #172).
    ///
    /// **What this catches.** A code emitted, asserted, or declared anywhere in
    /// the workspace's `.rs` files that no catalogue lists — a new parser
    /// diagnostic included, verified by renaming the parser's TYPL-303 emission
    /// and watching this fail and name the file.
    ///
    /// **What this does not catch**, and must not be read as covering:
    ///
    /// - a code assembled rather than spelled: `concat!("TYPL-", "303")`, or one
    ///   built at run time. The scan is textual. `diag_codes!` takes a `literal`
    ///   so the assembled form cannot be written inside it, and
    ///   `no_diagnostic_constant_is_declared_outside_the_macro` covers the
    ///   hand-written-constant case; a `concat!` at a *parser* emission site
    ///   evades both;
    /// - a code spelled **inside a longer literal**, such as
    ///   `"error[TYPL-905]: boom"`. A quote is required on both sides of the
    ///   code, which is what keeps prose out, and it is also what lets an
    ///   embedded code through;
    /// - a **four-digit** code, `"TYPL-9060"`. The scan takes exactly three
    ///   digits followed by the closing quote, matching the shape ADR-0007
    ///   decision 2 fixes. Neither of these two is live: an audit of all 104
    ///   `PREFIX-NNN` occurrences in `.rs` sources regardless of quoting found
    ///   the only uncatalogued ones are the reserved codes and the typl §16
    ///   codes named below, every one of them in prose;
    /// - a code written in a **comment**, which is stripped before the scan
    ///   runs. Nothing emits a diagnostic from a comment, and leaving comments
    ///   in made this file report its own prose about reserved and absent
    ///   codes;
    /// - a code written only in Markdown, in a `.typl`/`.ridl` fixture, or in a
    ///   snapshot. The typl reference §16 documents five codes no constant
    ///   declares — TYPL-107, TYPL-112, TYPL-205, TYPL-402 and TYPL-403 — so
    ///   widening the scan to `.md` would fail today. That inventory belongs to
    ///   issue #172, not to this guard;
    /// - a catalogued code that nothing emits;
    /// - a code **withdrawn** from a catalogue. Deleting an entry deletes its
    ///   constant, so any code a pass emits through `DiagCode::` stops the build
    ///   — but a code nothing references can be removed and nothing here
    ///   notices. The floor in
    ///   `catalog_entries_are_well_formed_ordered_and_unique` catches a bulk
    ///   withdrawal, not a single one;
    /// - a wrong severity, or a summary that describes the wrong rule, on an
    ///   entry that exists.
    #[test]
    fn codes_written_as_string_literals_are_all_catalogued() {
        let root = workspace_root();
        let mut sources = Vec::new();
        collect_rust_sources(&root, &mut sources);

        let catalogued: std::collections::BTreeSet<&str> = ALL_CATALOGS
            .iter()
            .flat_map(|(_, catalog)| catalog.iter().map(|entry| entry.code.as_str()))
            .collect();

        let mut uncatalogued: Vec<String> = Vec::new();
        let mut files_holding_codes = 0usize;
        let mut codes_outside_this_module: std::collections::BTreeSet<String> =
            std::collections::BTreeSet::new();

        for path in &sources {
            let text = std::fs::read_to_string(path)
                .unwrap_or_else(|err| panic!("cannot read {}: {err}", path.display()));
            // Comments first: a diagnostic is never emitted from one, and prose
            // about a code that is deliberately absent — a reserved number, a
            // worked example of the shape this file rejects — would otherwise
            // be reported as an escape.
            let text = strip_line_comments(&text);
            let literals = code_literals(&text);
            if !literals.is_empty() {
                files_holding_codes += 1;
            }
            let is_this_module = path.ends_with("ridl-core/src/diag.rs");
            for code in literals {
                if !catalogued.contains(code) {
                    uncatalogued.push(format!("{}: {code}", path.display()));
                }
                if !is_this_module {
                    codes_outside_this_module.insert(code.to_string());
                }
            }
        }

        assert!(
            uncatalogued.is_empty(),
            "these code strings are written in Rust sources but no catalogue \
             lists them, so the error index has nothing to key them on \
             and nothing connects them to a `DiagCode`. Declare each one in \
             `diag_codes!`:\n{}",
            uncatalogued.join("\n"),
        );

        // Width. Every assertion above is vacuous if the walk finds nothing, and
        // a walk rooted at the wrong directory finds nothing quietly. These
        // floors are well under what the workspace holds today — 79 `.rs` files,
        // 21 of them carrying a code, 92 distinct codes outside this module —
        // and fail loudly if the scan stops reaching past its own crate. The
        // three figures are measured, not maintained: they are a comment, and
        // the assertions below hold whether or not they drift.
        assert!(
            sources.len() >= 60,
            "the walk found only {} `.rs` files under {} — it is not reaching \
             the workspace",
            sources.len(),
            root.display(),
        );
        assert!(
            files_holding_codes >= 10,
            "only {files_holding_codes} files carried a code literal",
        );
        assert!(
            codes_outside_this_module.len() >= 60,
            "only {} distinct codes were seen outside `diag.rs` — the scan is \
             checking this module against itself",
            codes_outside_this_module.len(),
        );
    }

    /// No `DiagCode` constant is declared outside [`diag_codes!`], anywhere in
    /// the workspace.
    ///
    /// The scan above already reports a hand-written constant whose code is
    /// spelled as a literal, because the literal is what it looks for — but one
    /// whose code is assembled compiles and slips past it. This catches that
    /// form, and any other, by looking at the declaration rather than at the
    /// code string.
    ///
    /// The surface is the whole workspace, not this crate. An inherent
    /// `impl DiagCode` can only be written here, but the newtype's field is
    /// public, so any crate can construct one and give it a name. A constant of
    /// this type declared in `ridl-sem` with an assembled code compiles and
    /// passes both the suite and clippy when this walks `ridl-core` alone, so it
    /// walks everything.
    ///
    /// Matching is whitespace-insensitive and accepts a path-qualified type,
    /// because a declaration in another crate writes the type as
    /// `ridl_core::diag::…` and rustfmt may break it across lines. Comments are
    /// stripped first, so prose describing the forbidden shape — including this
    /// paragraph — does not report itself; the cost is that a `//` inside a
    /// string literal hides the rest of that line from the scan.
    ///
    /// It remains a textual check: it recognises the two shapes a `DiagCode`
    /// constant is written in and rejects everything else, so a declaration
    /// reworded to avoid both evades it. The two evasions are not symmetric,
    /// and only their combination gets through:
    ///
    /// - a declaration writing the type under an alias (`use … DiagCode as DC;`
    ///   then `const RIDL_199: DC = DC("RIDL-199");`) is invisible here, but its
    ///   code is spelled, so `codes_written_as_string_literals_are_all_catalogued`
    ///   reports it;
    /// - a declaration with an assembled code is invisible to that scan, but
    ///   names the type, so this one reports it — verified against a qualified,
    ///   line-broken `concat!` declaration in `ridl-sem` and against one in a
    ///   child module of `diag`;
    /// - **both at once** — an aliased type and an assembled code — passes the
    ///   whole workspace suite and clippy. That is a surviving escape, and it is
    ///   a deliberate act rather than the omission this file defends against.
    #[test]
    fn no_diagnostic_constant_is_declared_outside_the_macro() {
        // Assembled rather than spelled: this test lives in a file it scans, so
        // writing the shapes out whole would make the test report itself.
        let anchor = format!("DiagCode{}", '=');
        // The macro body, expanding one entry into its constant.
        let in_macro = format!("pubconst$konst:{anchor}DiagCode($code);");
        // The sentinel, which has no catalogue entry by design.
        let sentinel = format!("pubconstNONE:{anchor}DiagCode(\"\");");
        let accepted = [in_macro.as_str(), sentinel.as_str()];

        let root = workspace_root();
        let mut sources = Vec::new();
        collect_rust_sources(&root, &mut sources);
        assert!(
            sources.len() >= 60,
            "the walk found only {} `.rs` files under {} — it is not reaching \
             the workspace",
            sources.len(),
            root.display(),
        );

        let mut declarations = 0usize;
        for path in &sources {
            let text = std::fs::read_to_string(path)
                .unwrap_or_else(|err| panic!("cannot read {}: {err}", path.display()));
            let stripped = strip_line_comments(&text);
            let despaced: String = stripped.chars().filter(|c| !c.is_whitespace()).collect();

            for (at, _) in despaced.match_indices(&anchor) {
                let recognised = accepted.iter().any(|form| {
                    let offset = form.find(&anchor).expect("each form holds the anchor");
                    at >= offset && despaced[at - offset..].starts_with(form)
                });
                assert!(
                    recognised,
                    "{}: `…{}…` declares a `DiagCode` constant outside \
                     `diag_codes!`, so it carries no catalogue entry. Move it \
                     into the macro.",
                    path.display(),
                    &despaced[at.saturating_sub(40)..(at + 40).min(despaced.len())],
                );
                declarations += 1;
            }
        }
        assert_eq!(
            declarations, 2,
            "expected exactly two `DiagCode` constant declarations in the \
             workspace — the macro body and the `NONE` sentinel, both in this \
             file",
        );
    }

    /// The family overview's `FORM-` and `MANI-` tables list exactly the codes
    /// this module declares, at the same severities.
    ///
    /// The overview says of those two tables that `crates/ridl-core/src/diag.rs`
    /// "is the single source of truth these two tables mirror" — and until this
    /// test, nothing checked the mirror. A code added to one and not the other
    /// compiled and passed, and so did a severity that disagreed; the drift was
    /// found the ordinary way, by a reviewer reading both.
    ///
    /// **Codes and severities only.** The `Rule` column is prose written for a
    /// reader and the catalogue `summary` is written for the error index, so
    /// they are deliberately not compared — pinning two prose strings to each
    /// other would make every wording improvement a two-file edit for no gain.
    /// What this catches is a code present in one list and absent from the
    /// other, and a severity that disagrees. What it does not catch is a row
    /// whose prose describes the wrong rule.
    ///
    /// TYPL and RIDL have no counterpart here: their tables live in their own
    /// language references, and those tables carry codes no constant declares
    /// yet (typl §16 documents five, recorded in issue #172), so the same
    /// equality would fail today for a reason that is not drift.
    #[test]
    fn the_overview_form_and_mani_tables_mirror_the_catalogues() {
        let overview = workspace_root().join("docs/specification/ridl-family-overview.md");
        let text = std::fs::read_to_string(&overview)
            .unwrap_or_else(|err| panic!("cannot read {}: {err}", overview.display()));

        // `| CODE | rule | severity |`, tolerant of the column padding prim
        // applies. A row whose severity word is unknown is a malformed table,
        // not something to skip quietly.
        let mut documented: Vec<(String, Severity)> = Vec::new();
        for line in text.lines() {
            let mut cells = line.split('|').map(str::trim);
            if cells.next() != Some("") {
                continue;
            }
            let (Some(code), Some(_rule), Some(severity)) =
                (cells.next(), cells.next(), cells.next())
            else {
                continue;
            };
            if !(code.starts_with("FORM-") || code.starts_with("MANI-")) {
                continue;
            }
            let severity = match severity {
                "error" => Severity::Error,
                "warning" => Severity::Warning,
                "info" => Severity::Info,
                other => panic!("{code} in the overview carries no severity: `{other}`"),
            };
            documented.push((code.to_string(), severity));
        }

        let declared: Vec<(String, Severity)> = FORM_CATALOG
            .iter()
            .chain(MANI_CATALOG)
            .map(|entry| (entry.code.as_str().to_string(), entry.severity))
            .collect();

        let names = |rows: &[(String, Severity)]| -> Vec<String> {
            let mut names: Vec<String> = rows.iter().map(|(code, _)| code.clone()).collect();
            names.sort();
            names
        };
        assert_eq!(
            names(&documented),
            names(&declared),
            "the family overview §7 tables and the FORM/MANI catalogues list \
             different codes — {} documents the two namespaces `diag.rs` owns, \
             so a code minted in one belongs in the other",
            overview.display(),
        );

        for (code, severity) in &declared {
            let (_, documented_severity) = documented
                .iter()
                .find(|(name, _)| name == code)
                .expect("the code sets are equal");
            assert_eq!(
                documented_severity, severity,
                "{code} is {severity:?} in the catalogue and \
                 {documented_severity:?} in the overview",
            );
        }

        // Width: a scan that matched nothing would satisfy both assertions
        // against an empty catalogue, and cannot against a real one.
        assert!(
            documented.len() >= 25,
            "only {} rows were read out of the overview tables — the parse is \
             not finding them",
            documented.len(),
        );
    }

    /// Whether `rest` — the source just past a `"expected {` — closes the
    /// format string immediately as `ident:?}"`, making the whole message a
    /// `Debug`-formatted value and nothing else.
    ///
    /// That exact shape is what reaches [`punctuation_glyph`]: anything with
    /// prose after the placeholder (`"expected {text:?} to parse"`) is not a
    /// bare token name, and a `Display` placeholder (`"expected {name}"`) is not
    /// a `Debug` name. Both occur in the workspace and both are correctly
    /// ignored. What this does not catch is an emitter that formats the name
    /// through a variable rather than inline; no such site exists, and the
    /// recurrence worth guarding is a second `expect`-shaped helper.
    fn is_whole_debug_message(rest: &str) -> bool {
        let Some(colon) = rest.find(':') else {
            return false;
        };
        let placeholder = &rest[..colon];
        !placeholder.is_empty()
            && placeholder
                .chars()
                .all(|c| c.is_ascii_alphanumeric() || c == '_')
            && rest[colon..].starts_with(":?}\"")
    }

    /// `text` with every `//` line comment removed, so prose about a forbidden
    /// code shape is not mistaken for the shape itself. A `//` inside a string
    /// literal takes the rest of its line with it.
    fn strip_line_comments(text: &str) -> String {
        text.lines()
            .map(|line| match line.find("//") {
                Some(at) => &line[..at],
                None => line,
            })
            .collect::<Vec<_>>()
            .join("\n")
    }

    /// The workspace root: two levels above `crates/ridl-core`.
    fn workspace_root() -> std::path::PathBuf {
        let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .parent()
            .and_then(std::path::Path::parent)
            .expect("`crates/ridl-core` sits two levels below the workspace root")
            .to_path_buf();
        let manifest = std::fs::read_to_string(root.join("Cargo.toml"))
            .unwrap_or_else(|err| panic!("no manifest at {}: {err}", root.display()));
        assert!(
            manifest.contains("[workspace]"),
            "{} is not the workspace root",
            root.display(),
        );
        root
    }

    /// Every `.rs` file under `dir`, skipping `target` and dot-directories — the
    /// latter keeps the walk out of `.git` and out of any `.claude/worktrees`
    /// checkout of this same repository.
    fn collect_rust_sources(dir: &std::path::Path, out: &mut Vec<std::path::PathBuf>) {
        let entries = std::fs::read_dir(dir)
            .unwrap_or_else(|err| panic!("cannot read {}: {err}", dir.display()));
        for entry in entries {
            let entry = entry.unwrap_or_else(|err| panic!("cannot read {}: {err}", dir.display()));
            let name = entry.file_name();
            let name = name.to_string_lossy();
            if name.starts_with('.') || name == "target" {
                continue;
            }
            let path = entry.path();
            if path.is_dir() {
                collect_rust_sources(&path, out);
            } else if path.extension().is_some_and(|extension| extension == "rs") {
                out.push(path);
            }
        }
    }

    /// Every `"PREFIX-NNN"` string literal in `text`, where `PREFIX` is two or
    /// more uppercase ASCII letters.
    ///
    /// The quotes are required on both sides, which is what keeps prose out: the
    /// doc comments in this module name RIDL-111 as reserved and
    /// not yet declared, and a scan that read unquoted text would report them.
    /// Matching is position-local rather than quote-pairing, so an escaped quote
    /// earlier in a string cannot shift the scan out of alignment.
    fn code_literals(text: &str) -> Vec<&str> {
        let bytes = text.as_bytes();
        let mut found = Vec::new();
        for dash in 0..bytes.len() {
            if bytes[dash] != b'-' || dash + 4 >= bytes.len() || bytes[dash + 4] != b'"' {
                continue;
            }
            if !bytes[dash + 1..dash + 4].iter().all(u8::is_ascii_digit) {
                continue;
            }
            let mut start = dash;
            while start > 0 && bytes[start - 1].is_ascii_uppercase() {
                start -= 1;
            }
            if dash - start < 2 || start == 0 || bytes[start - 1] != b'"' {
                continue;
            }
            found.push(&text[start..dash + 4]);
        }
        found
    }
}

#[cfg(test)]
mod json_tests {
    use super::*;

    #[test]
    fn id_of_finds_an_interned_path_and_interns_nothing() {
        let mut sources = SourceMap::new();
        let a = sources.file_id("a.ridl", "x\n");
        let b = sources.file_id("b.ridl", "y\n");
        assert_eq!(sources.id_of("a.ridl"), Some(a));
        assert_eq!(sources.id_of("b.ridl"), Some(b));
        assert_eq!(sources.id_of("c.ridl"), None);
        assert_eq!(
            sources.iter_files().count(),
            2,
            "a lookup of an unknown path adds no file"
        );
    }

    #[test]
    fn line_col_is_one_based_and_counts_chars() {
        let text = "ab\ncé\n";
        assert_eq!(
            line_col(text, TextSize::from(0)),
            LineCol { line: 1, column: 1 }
        );
        assert_eq!(
            line_col(text, TextSize::from(2)),
            LineCol { line: 1, column: 3 }
        );
        assert_eq!(
            line_col(text, TextSize::from(3)),
            LineCol { line: 2, column: 1 }
        );
        // `é` is two bytes; the column after it is the third character.
        assert_eq!(
            line_col(text, TextSize::from(6)),
            LineCol { line: 2, column: 3 }
        );
        // An offset past the end clamps to the end of the text.
        assert_eq!(
            line_col(text, TextSize::from(99)),
            LineCol { line: 3, column: 1 }
        );
    }

    #[test]
    fn source_map_line_col_pins_columns_including_a_mid_character_offset() {
        // Lines: "aé" (3 bytes + LF), "\u{1F600}x" (5 bytes + CRLF), "z" (lone CR), "end".
        let text = "a\u{e9}\n\u{1F600}x\r\nz\rend";
        let mut sources = SourceMap::new();
        let id = sources.file_id("a.ridl", text);
        let at = |offset: u32| sources.line_col(id, TextSize::from(offset)).unwrap();
        assert_eq!(at(0), LineCol { line: 1, column: 1 });
        // Offset 2 is inside the two-byte `\u{e9}`: it moves back to offset 1.
        assert_eq!(at(2), LineCol { line: 1, column: 2 });
        assert_eq!(at(3), LineCol { line: 1, column: 3 });
        assert_eq!(at(4), LineCol { line: 2, column: 1 });
        // Offsets 5 to 7 are inside the four-byte emoji: they move back to 4.
        assert_eq!(at(5), LineCol { line: 2, column: 1 });
        assert_eq!(at(7), LineCol { line: 2, column: 1 });
        assert_eq!(at(8), LineCol { line: 2, column: 2 });
        // The CR of the CRLF pair is the last column of its line.
        assert_eq!(at(9), LineCol { line: 2, column: 3 });
        assert_eq!(at(11), LineCol { line: 3, column: 1 });
        assert_eq!(at(12), LineCol { line: 3, column: 2 });
        assert_eq!(at(13), LineCol { line: 4, column: 1 });
        assert_eq!(at(99), LineCol { line: 4, column: 4 });
        assert_eq!(sources.line_col(FileId::DETACHED, TextSize::from(0)), None);
    }

    #[test]
    fn source_map_line_col_agrees_with_the_free_function_at_every_offset() {
        let text = "a\u{e9}\n\u{1F600}x\r\nz\r\r\nend\r";
        let mut sources = SourceMap::new();
        let id = sources.file_id("a.ridl", text);
        for offset in 0..=text.len() as u32 + 2 {
            assert_eq!(
                sources.line_col(id, TextSize::from(offset)),
                Some(line_col(text, TextSize::from(offset))),
                "offset {offset}"
            );
        }
    }

    #[test]
    fn line_col_counts_a_lone_cr_as_a_line_break() {
        let text = "ab\rcd\re";
        assert_eq!(
            line_col(text, TextSize::from(2)),
            LineCol { line: 1, column: 3 }
        );
        assert_eq!(
            line_col(text, TextSize::from(3)),
            LineCol { line: 2, column: 1 }
        );
        assert_eq!(
            line_col(text, TextSize::from(4)),
            LineCol { line: 2, column: 2 }
        );
        assert_eq!(
            line_col(text, TextSize::from(6)),
            LineCol { line: 3, column: 1 }
        );
    }

    #[test]
    fn line_col_counts_a_final_lone_cr_as_a_line_break() {
        assert_eq!(
            line_col("ab\r", TextSize::from(3)),
            LineCol { line: 2, column: 1 }
        );
    }

    #[test]
    fn line_col_counts_a_crlf_pair_as_one_line_break() {
        let text = "ab\r\ncd";
        // The CR of a CRLF pair is the last character of its line.
        assert_eq!(
            line_col(text, TextSize::from(3)),
            LineCol { line: 1, column: 4 }
        );
        assert_eq!(
            line_col(text, TextSize::from(4)),
            LineCol { line: 2, column: 1 }
        );
        // A CR followed by a CRLF pair is two line breaks: the lone CR, then
        // the pair.
        let text = "a\r\r\nb";
        assert_eq!(
            line_col(text, TextSize::from(4)),
            LineCol { line: 3, column: 1 }
        );
    }

    /// (driftsys/ridl#788) `lines` splits on the same rule `line_col` counts
    /// on: an LF, a CRLF pair or a lone CR. Every separator is one byte, so a
    /// caller that tracks byte offsets can advance by `line.len() + 1`.
    #[test]
    fn lines_splits_on_lf_crlf_and_a_lone_cr() {
        assert_eq!(
            lines("a\nb\r\nc\rd").collect::<Vec<_>>(),
            ["a", "b\r", "c", "d"]
        );
        assert_eq!(lines("").collect::<Vec<_>>(), [""]);
        assert_eq!(lines("a\n").collect::<Vec<_>>(), ["a", ""]);
        assert_eq!(lines("a\r").collect::<Vec<_>>(), ["a", ""]);
        // A CR followed by a CRLF pair is two breaks, as `line_col` counts it.
        assert_eq!(lines("a\r\r\nb").collect::<Vec<_>>(), ["a", "\r", "b"]);
        // Every separator is one byte.
        for text in ["a\nb\r\nc\rd", "a\r\r\nb", "x"] {
            let rebuilt: usize = lines(text).map(|line| line.len() + 1).sum::<usize>() - 1;
            assert_eq!(rebuilt, text.len(), "{text:?}");
        }
    }

    #[test]
    fn the_line_break_helpers_follow_the_same_rule() {
        assert!(ends_with_line_break("a\n"));
        assert!(ends_with_line_break("a\r"));
        assert!(ends_with_line_break("a\r\n"));
        assert!(!ends_with_line_break("a"));

        assert_eq!(after_last_line_break("a\n  "), Some(2));
        assert_eq!(after_last_line_break("a\r  "), Some(2));
        assert_eq!(after_last_line_break("a\r\n  "), Some(3));
        assert_eq!(after_last_line_break("  "), None);

        assert_eq!(count_line_breaks("a\n\nb"), 2);
        assert_eq!(count_line_breaks("a\r\rb"), 2);
        assert_eq!(count_line_breaks("a\r\n\r\nb"), 2);
        assert_eq!(count_line_breaks("ab"), 0);

        assert_eq!(line_ending_of("a\r\nb"), "\r\n");
        assert_eq!(line_ending_of("a\rb"), "\r");
        assert_eq!(line_ending_of("a\nb"), "\n");
        assert_eq!(line_ending_of("ab"), "\n");
        // A text with both a pair and a lone CR takes the pair.
        assert_eq!(line_ending_of("a\r\nb\rc"), "\r\n");
    }

    #[test]
    fn to_json_projects_spans_and_fixits_onto_lines_and_columns() {
        let mut sources = SourceMap::new();
        let file = sources.file_id("a.typl", "package p\ntype X:\n");
        let span = Span {
            file,
            range: TextRange::new(TextSize::from(10), TextSize::from(17)),
        };
        // A different span from the primary one — a different line and a
        // different column — so a fix-it's span cannot pass this test by
        // being serialized from the primary span instead of its own.
        let fixit_span = Span {
            file,
            range: TextRange::new(TextSize::from(8), TextSize::from(9)),
        };
        let diagnostic = Diagnostic {
            // A real catalogued code, not a fabricated literal: the
            // `codes_written_as_string_literals_are_all_catalogued` workspace
            // scan rejects any `PREFIX-NNN` string literal that is not in a
            // catalogue, including one written in a test fixture.
            code: DiagCode::TYPL_009,
            severity: Severity::Error,
            message: "expected a type".to_string(),
            primary: span,
            labels: Vec::new(),
            fixits: vec![FixIt {
                span: fixit_span,
                replacement: "type X: integer".to_string(),
                label: "give `X` a backing type".to_string(),
            }],
        };

        let json = to_json(&[diagnostic], &sources);

        assert_eq!(json.len(), 1);
        let first = &json[0];
        assert_eq!(first.code, "TYPL-009");
        assert_eq!(first.severity, "error");
        assert_eq!(first.message, "expected a type");
        assert_eq!(first.span.path, "a.typl");
        assert_eq!(first.span.start, LineCol { line: 2, column: 1 });
        assert_eq!(first.span.end, LineCol { line: 2, column: 8 });
        assert_eq!(first.fixes.len(), 1);
        assert_eq!(first.fixes[0].label, "give `X` a backing type");
        assert_eq!(first.fixes[0].replacement, "type X: integer");
        assert_eq!(
            first.fixes[0].span.start,
            LineCol { line: 1, column: 9 },
            "the fix-it's span is its own, not the primary span",
        );
        assert_eq!(
            first.fixes[0].span.end,
            LineCol {
                line: 1,
                column: 10
            }
        );
    }

    /// The struct-field assertions in the test above are checked against
    /// `JsonDiagnostic` itself and stay green through a consistent field
    /// rename or an added `#[serde(rename = ...)]` on the struct. This
    /// snapshot instead pins the serialized JSON key names — the actual wire
    /// contract the MCP `ridl_check` tool and `ridl check --format json` are
    /// both required to emit identically.
    #[test]
    fn to_json_snapshot_pins_the_wire_key_names() {
        let mut sources = SourceMap::new();
        let file = sources.file_id("a.typl", "package p\ntype X:\n");
        let span = Span {
            file,
            range: TextRange::new(TextSize::from(10), TextSize::from(17)),
        };
        // A different span from the primary one, so the snapshot cannot pass
        // by serializing the fix-it's span from the primary span instead of
        // its own.
        let fixit_span = Span {
            file,
            range: TextRange::new(TextSize::from(8), TextSize::from(9)),
        };
        let diagnostic = Diagnostic {
            code: DiagCode::TYPL_009,
            severity: Severity::Error,
            message: "expected a type".to_string(),
            primary: span,
            labels: Vec::new(),
            fixits: vec![FixIt {
                span: fixit_span,
                replacement: "type X: integer".to_string(),
                label: "give `X` a backing type".to_string(),
            }],
        };

        insta::assert_json_snapshot!(to_json(&[diagnostic], &sources));
    }

    /// `lint` names the code's lint and is omitted, not `null`, for an Error
    /// code (docs/book/cli-reference.md). The struct assertions check the
    /// value; the snapshot pins that the key is absent from the serialized
    /// element, which no struct assertion can see.
    #[test]
    fn to_json_names_the_lint_and_omits_it_for_an_error_code() {
        let mut sources = SourceMap::new();
        let file = sources.file_id("a.ridl", "package p\n");
        let span = Span {
            file,
            range: TextRange::new(TextSize::from(0), TextSize::from(7)),
        };
        let diagnostic = |code, severity| Diagnostic {
            code,
            severity,
            message: "m".to_string(),
            primary: span,
            labels: Vec::new(),
            fixits: Vec::new(),
        };
        let json = to_json(
            &[
                diagnostic(DiagCode::RIDL_100, Severity::Warning),
                diagnostic(DiagCode::TYPL_009, Severity::Error),
            ],
            &sources,
        );

        assert_eq!(json[0].code, "RIDL-100");
        assert_eq!(json[0].lint.as_deref(), Some("missing-timing"));
        assert_eq!(json[1].code, "TYPL-009");
        assert_eq!(json[1].lint, None);
        insta::assert_json_snapshot!("to_json_lint_field", json);
    }

    #[test]
    fn to_json_tolerates_a_span_on_an_unknown_file() {
        let sources = SourceMap::new();
        let diagnostic = Diagnostic {
            code: DiagCode::MANI_101,
            severity: Severity::Warning,
            message: "detached".to_string(),
            primary: Span {
                file: FileId::DETACHED,
                range: TextRange::new(TextSize::from(0), TextSize::from(0)),
            },
            labels: Vec::new(),
            fixits: Vec::new(),
        };
        let json = to_json(&[diagnostic], &sources);
        assert_eq!(json[0].severity, "warning");
        assert_eq!(json[0].span.path, "");
        assert_eq!(json[0].span.start, LineCol { line: 1, column: 1 });
    }

    /// A source map holding two files, with a diagnostic whose primary span
    /// and label span both point into the second one. Every other JSON
    /// fixture in this module registers exactly one file, under which
    /// `json_span` resolving every span against a hard-coded `FileId(0)`
    /// would still pass. The two files here also lay out their lines
    /// differently, so a wrong-file lookup reads the wrong line and column,
    /// not only the wrong path.
    #[test]
    fn to_json_resolves_spans_in_the_second_of_two_files() {
        let mut sources = SourceMap::new();
        let _first = sources.file_id("a.typl", "package p\n");
        let second = sources.file_id("b.typl", "package p\nimport a\ntype Y:\n");
        let primary = Span {
            file: second,
            range: TextRange::new(TextSize::from(19), TextSize::from(26)),
        };
        let label_span = Span {
            file: second,
            range: TextRange::new(TextSize::from(10), TextSize::from(18)),
        };
        let diagnostic = Diagnostic {
            code: DiagCode::TYPL_009,
            severity: Severity::Error,
            message: "expected a type".to_string(),
            primary,
            labels: vec![Label {
                span: label_span,
                message: "imported here".to_string(),
            }],
            fixits: Vec::new(),
        };

        let json = to_json(&[diagnostic], &sources);

        let first = &json[0];
        assert_eq!(first.span.path, "b.typl");
        assert_eq!(first.span.start, LineCol { line: 3, column: 1 });
        assert_eq!(first.span.end, LineCol { line: 3, column: 8 });
        assert_eq!(first.labels.len(), 1);
        assert_eq!(first.labels[0].message, "imported here");
        assert_eq!(first.labels[0].span.path, "b.typl");
        assert_eq!(first.labels[0].span.start, LineCol { line: 2, column: 1 });
        assert_eq!(first.labels[0].span.end, LineCol { line: 2, column: 9 });
    }

    /// The serialized key names of a label are part of the agent-facing
    /// contract; the typed fields alone do not pin them.
    #[test]
    fn to_json_serializes_a_label_as_message_and_span() {
        let mut sources = SourceMap::new();
        let file = sources.file_id("a.typl", "package a\n");
        let span = Span {
            file,
            range: TextRange::new(TextSize::from(0), TextSize::from(7)),
        };
        let diagnostic = Diagnostic {
            code: DiagCode::TYPL_009,
            severity: Severity::Error,
            message: "expected a type".to_string(),
            primary: span,
            labels: vec![Label {
                span,
                message: "declared here".to_string(),
            }],
            fixits: Vec::new(),
        };

        let value = serde_json::to_value(to_json(&[diagnostic], &sources)).unwrap();

        let label = value[0]["labels"][0].as_object().unwrap();
        let mut keys: Vec<&str> = label.keys().map(String::as_str).collect();
        keys.sort_unstable();
        assert_eq!(keys, ["message", "span"]);
        assert_eq!(label["message"], "declared here");
    }

    /// `Severity::Info` renders as `"info"`. The other two variants
    /// (`"error"`, `"warning"`) are already exercised above.
    #[test]
    fn to_json_reports_info_severity() {
        let sources = SourceMap::new();
        let diagnostic = Diagnostic {
            code: DiagCode::TYPL_115,
            severity: Severity::Info,
            message: "type has no derivable init value".to_string(),
            primary: Span {
                file: FileId::DETACHED,
                range: TextRange::new(TextSize::from(0), TextSize::from(0)),
            },
            labels: Vec::new(),
            fixits: Vec::new(),
        };
        let json = to_json(&[diagnostic], &sources);
        assert_eq!(json[0].severity, "info");
    }

    /// `code` stays present on the wire, as an empty string, for a diagnostic
    /// carrying [`DiagCode::NONE`] — never omitted or turned into `null`. A
    /// snapshot pins the whole serialized object, so a `#[serde(skip_serializing_if
    /// = "String::is_empty")]` mutation on `code` (which a struct-field-only
    /// assertion would not catch) drops the key and fails this comparison.
    #[test]
    fn to_json_keeps_the_code_field_present_when_empty() {
        let sources = SourceMap::new();
        let diagnostic = Diagnostic {
            code: DiagCode::NONE,
            severity: Severity::Error,
            message: "expected a type, but `FROB` names a constant".to_string(),
            primary: Span {
                file: FileId::DETACHED,
                range: TextRange::new(TextSize::from(0), TextSize::from(0)),
            },
            labels: Vec::new(),
            fixits: Vec::new(),
        };
        insta::assert_json_snapshot!(to_json(&[diagnostic], &sources));
    }
}
