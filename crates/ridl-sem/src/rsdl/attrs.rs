//! The attribute blocks of the rsdl declarations and lines (rsdl reference §5).
//!
//! Every plain and every namespaced key is looked up in the attribute
//! registry (`ridl_core::attributes`), the one allow-list. A key with no row is
//! FORM-106, a key whose row does not name this site is FORM-107, and a key
//! twice in one block is FORM-108. Predicate keys use the same lookup and
//! placement checks; the registry gives them no legal rsdl site. A `namespace.key` is a backend key, carried
//! uninterpreted. The value rules of the core keys are RSDL-305 (`instances`),
//! RSDL-313 (`external`), RSDL-908 (`tier`), RSDL-709 (`depth`, `slots`,
//! `budget`) and RSDL-710 (`file`).
//!
//! The ridl member check (`check::Checker::check_member_attrs`) raises the same
//! three FORM codes, but it is a method of the package checker, bound to the
//! interaction kinds and to package-relative file ids, so it is not called
//! from here. The messages keep its wording.

use std::collections::HashSet;

use ridl_core::db::InputFile;
use ridl_core::diag::DiagCode;
use ridl_syntax::ast::{self, AstNode};

use super::{
    BackendKey, DeclAttrs, Named, Reporter, Site, Sizing, Tier, UNIT_INSTANCE, WrittenValue,
    is_lower_camel, is_screaming_snake,
};
use crate::resolve::significant_text;

/// Where an attribute block sits (rsdl §3 table): one of the five declaration
/// kinds, a placement line (a member line of a `machine`), or any other line.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum AttrSite {
    System,
    Component,
    Distribution,
    Deployment,
    Machine,
    Placement,
    Line,
}

impl AttrSite {
    fn noun(self) -> &'static str {
        match self {
            Self::System => "a `system`",
            Self::Component => "a `component`",
            Self::Distribution => "a `distribution`",
            Self::Deployment => "a `deployment`",
            Self::Machine => "a `machine`",
            Self::Placement => "a placement line",
            Self::Line => "a line",
        }
    }

    /// The registry site this block sits on.
    fn registry_site(self) -> ridl_core::attributes::Site {
        use ridl_core::attributes::Site;
        match self {
            Self::System => Site::System,
            Self::Component => Site::Component,
            Self::Distribution => Site::Distribution,
            Self::Deployment => Site::Deployment,
            Self::Machine => Site::Machine,
            Self::Placement => Site::Placement,
            Self::Line => Site::Line,
        }
    }
}

/// What one attribute block yields. A line uses `attrs.backend_keys` only, and
/// a placement line `sizing` beside it: the other fields stay empty, because
/// every other rsdl-owned key on a line is FORM-107.
#[derive(Debug, Default)]
pub(super) struct ReadAttrs {
    pub(super) attrs: DeclAttrs,
    pub(super) instances: Option<Vec<Named>>,
    pub(super) external: bool,
    pub(super) tier: Option<Tier>,
    pub(super) sizing: Sizing,
    /// The site of the `depth` attribute when `sizing.depth` is read, for
    /// RSDL-805 to point at the value rather than at the line.
    pub(super) depth_site: Option<Site>,
    /// `file = "stem"` on a deployment, when the value is a valid stem
    /// (RSDL-710).
    pub(super) file: Option<String>,
    /// Whether a `file` key was written and its value was rejected: by
    /// RSDL-710, or by the parser for a string literal with no value
    /// (FORM-102).
    pub(super) file_rejected: bool,
}

/// Reads `block` at `at`, reporting every key rule of rsdl §5.
pub(super) fn read(
    block: Option<ast::AttrBlock>,
    at: AttrSite,
    file: InputFile,
    reporter: &mut Reporter,
) -> ReadAttrs {
    let mut out = ReadAttrs::default();
    let Some(block) = block else {
        return out;
    };
    let mut seen: HashSet<String> = HashSet::new();
    for attribute in block.attributes() {
        let site = Site {
            file,
            range: attribute.syntax().text_range(),
        };
        let segments: Vec<String> = attribute
            .key_segments()
            .filter_map(|name| Some(name.ident_token()?.text().to_string()))
            .collect();
        let key = if let Some(predicate) = attribute
            .require_token()
            .or_else(|| attribute.ensure_token())
        {
            predicate.text().to_string()
        } else {
            // A key the parser could not read — a reserved word, a dangling `.` —
            // already drew its parse error.
            match (segments.as_slice(), attribute.dot_token().is_some()) {
                ([key], false) => key.clone(),
                ([namespace, key], true) => format!("{namespace}.{key}"),
                _ => continue,
            }
        };
        if !seen.insert(key.clone()) {
            reporter.error(
                DiagCode::FORM_108,
                site,
                format!("duplicate attribute key `{key}`"),
            );
            continue;
        }
        if let [namespace, key_name] = segments.as_slice() {
            if is_lower_camel(namespace) && is_lower_camel(key_name) {
                debug_assert!(
                    ridl_core::attributes::backend_pattern().allows(at.registry_site()),
                    "every rsdl site takes a backend key"
                );
                out.attrs.backend_keys.push(BackendKey {
                    namespace: namespace.clone(),
                    key: key_name.clone(),
                    value: attribute.value().map(|value| written(&value)),
                    site,
                });
            } else {
                reporter.error(
                    DiagCode::FORM_106,
                    site,
                    format!(
                        "unknown attribute key `{key}` — a backend key is a camelCase namespace, \
                         a dot and a camelCase key (rsdl reference §5)"
                    ),
                );
            }
            continue;
        }
        let Some(row) = ridl_core::attributes::lookup(&key) else {
            reporter.error(
                DiagCode::FORM_106,
                site,
                format!("unknown attribute key `{key}`"),
            );
            continue;
        };
        if !row.allows(at.registry_site()) {
            let message = if at == AttrSite::Line {
                format!(
                    "attribute `{key}` not valid on a line — a line takes backend keys only \
                     (rsdl reference §5)"
                )
            } else if at == AttrSite::Placement {
                format!(
                    "attribute `{key}` not valid on {} — a placement line takes backend keys and \
                     the sizing keys `depth`, `slots` and `budget` (rsdl reference §5)",
                    at.noun()
                )
            } else {
                format!(
                    "attribute `{key}` not valid on {} (rsdl reference §5)",
                    at.noun()
                )
            };
            reporter.error(DiagCode::FORM_107, site, message);
            continue;
        }
        let value = attribute.value();
        match key.as_str() {
            "instances" => out.instances = Some(instances(value, site, file, reporter)),
            "external" => {
                if value.is_some() {
                    reporter.error(
                        DiagCode::RSDL_313,
                        site,
                        "`external` is a flag and takes no value — write `[ external ]` \
                         (rsdl reference §5)"
                            .to_string(),
                    );
                }
                out.external = true;
            }
            "tier" => out.tier = tier(value, site, reporter),
            // `slots = 50ms`: the parser refused the value and reported
            // FORM-101, which stops the build; a second report would describe
            // the key as bare.
            "depth" | "slots" | "budget" | "file"
                if value.is_none() && attribute.eq_token().is_some() => {}
            "file" => {
                out.file = file_stem(value, site, reporter);
                out.file_rejected |= out.file.is_none();
            }
            "depth" | "slots" | "budget" => {
                sizing_key(&key, value, site, reporter, &mut out.sizing);
                if key == "depth" && out.sizing.depth.is_some() {
                    out.depth_site = Some(site);
                }
            }
            "labels" => out.attrs.labels = labels(value, site, reporter),
            "deprecated" => out.attrs.deprecated = deprecated(value, site, reporter),
            _ => {}
        }
    }
    out
}

/// `instances = (a, b, …)` (rsdl §7): the camelCase names, and a written
/// `Unit`, which RSDL-307 reports in the closure check. A value that is not a
/// parenthesised list, an empty list, and an item that is not a camelCase
/// name are RSDL-305.
fn instances(
    value: Option<ast::AttrValue>,
    site: Site,
    file: InputFile,
    reporter: &mut Reporter,
) -> Vec<Named> {
    const RULE: &str = "`instances` takes a parenthesised list of one or more camelCase names, \
                        such as `instances = (primary, backup)` (rsdl reference §7)";
    let Some(list) = value.filter(|value| value.l_paren_token().is_some()) else {
        reporter.error(DiagCode::RSDL_305, site, RULE.to_string());
        return Vec::new();
    };
    let items: Vec<ast::AttrValue> = list.values().collect();
    if items.is_empty() {
        reporter.error(DiagCode::RSDL_305, site, RULE.to_string());
        return Vec::new();
    }
    let mut names = Vec::new();
    for item in items {
        let item_site = Site {
            file,
            range: item.syntax().text_range(),
        };
        match bare_name(&item) {
            Some(name) if is_lower_camel(&name) || name == UNIT_INSTANCE => names.push(Named {
                name,
                site: item_site,
            }),
            _ => reporter.error(
                DiagCode::RSDL_305,
                item_site,
                format!(
                    "`{}` is not a camelCase instance name — {RULE}",
                    significant_text(item.syntax())
                ),
            ),
        }
    }
    names
}

/// `tier = PLATFORM` or `tier = APPLICATION` (rsdl §3.3); any other value,
/// or none, is RSDL-908.
fn tier(value: Option<ast::AttrValue>, site: Site, reporter: &mut Reporter) -> Option<Tier> {
    match value.as_ref().and_then(bare_name).as_deref() {
        Some("PLATFORM") => Some(Tier::Platform),
        Some("APPLICATION") => Some(Tier::Application),
        _ => {
            reporter.error(
                DiagCode::RSDL_908,
                site,
                "`tier` is `PLATFORM` or `APPLICATION` (rsdl reference §3.3)".to_string(),
            );
            None
        }
    }
}

/// `depth = n`, `slots = n` or `budget = n` (rsdl §5): an integer literal
/// within the key's range, written into `into`. Any other value — none, a
/// negated number, a list, a string, a name, or an integer outside the range —
/// is RSDL-709, and `into` keeps what it held.
fn sizing_key(
    key: &str,
    value: Option<ast::AttrValue>,
    site: Site,
    reporter: &mut Reporter,
    into: &mut Sizing,
) {
    let (lo, hi): (u64, u64) = match key {
        "depth" => (1, u64::from(u32::MAX)),
        "slots" => (1, 65536),
        _ => (1, u64::MAX),
    };
    let integer = value
        .as_ref()
        .and_then(ast::AttrValue::literal)
        .filter(|literal| literal.minus_token().is_none())
        .and_then(|literal| literal.int_number_token())
        .and_then(|token| token.text().parse::<u64>().ok())
        .filter(|integer| (lo..=hi).contains(integer));
    let Some(integer) = integer else {
        let written = match &value {
            Some(value) => format!("`{}`", significant_text(value.syntax())),
            None => format!("a bare `{key}`"),
        };
        reporter.error(
            DiagCode::RSDL_709,
            site,
            format!(
                "`{key}` takes an integer from {lo} to {hi}, written `{key} = <n>`; {written} \
                 is not one (rsdl reference §5)"
            ),
        );
        return;
    };
    // `depth` and `slots` are bounded by `hi` to fit a `u32`.
    match key {
        "depth" => into.depth = u32::try_from(integer).ok(),
        "slots" => into.slots = u32::try_from(integer).ok(),
        _ => into.budget = Some(integer),
    }
}

/// `file = "stem"` on a deployment (rsdl §3.4): the value of the string
/// literal, when it is a valid stem (`ridl_ir::artifact::is_valid_file_stem`). Any
/// other value — none, a name, a number, a list, or a string that is not a
/// valid stem — is RSDL-710. A string literal with no value draws nothing
/// here: the parser reports it (FORM-102).
fn file_stem(value: Option<ast::AttrValue>, site: Site, reporter: &mut Reporter) -> Option<String> {
    let written_string = value
        .as_ref()
        .and_then(ast::AttrValue::literal)
        .and_then(|literal| literal.string_lit_token())
        .map(|token| ridl_syntax::string_value(token.text()));
    if matches!(written_string, Some(Err(_))) {
        return None;
    }
    let stem = written_string
        .and_then(Result::ok)
        .filter(|stem| ridl_ir::artifact::is_valid_file_stem(stem));
    if stem.is_none() {
        let written = match &value {
            Some(value) => format!("`{}`", significant_text(value.syntax())),
            None => "a bare `file`".to_string(),
        };
        reporter.error(
            DiagCode::RSDL_710,
            site,
            format!(
                "`file` takes a string of lowercase letters, digits, `.`, `_` and `-` that starts \
                 and ends with a letter or a digit, holds no `..` and whose part before the \
                 first `.` is not a Windows device name such as `con` or `nul`, written \
                 `file = \"<stem>\"`; {written} is not one (rsdl reference §3.4)"
            ),
        );
    }
    stem
}

/// `labels = (LABEL, …)` (rsdl §5, general form §4.7). A value of another shape
/// draws FORM-101 — the rsdl §16 table mints no code for it — and is dropped.
fn labels(value: Option<ast::AttrValue>, site: Site, reporter: &mut Reporter) -> Vec<String> {
    let labels: Option<Vec<String>> = value
        .filter(|value| value.l_paren_token().is_some())
        .and_then(|list| {
            list.values()
                .map(|item| bare_name(&item).filter(|name| is_screaming_snake(name)))
                .collect()
        });
    match labels {
        Some(labels) if !labels.is_empty() => labels,
        _ => {
            reporter.error(
                DiagCode::FORM_101,
                site,
                "expected `labels = (LABEL, …)`, a parenthesised list of SCREAMING_SNAKE \
                 labels (rsdl reference §5)"
                    .to_string(),
            );
            Vec::new()
        }
    }
}

/// `deprecated = "reason"` (rsdl §5, general form §4.7): the value of the
/// string literal. A value of another shape draws FORM-101 and is dropped, and
/// so is a literal with an invalid escape or a raw control character, which the
/// parser reports.
fn deprecated(
    value: Option<ast::AttrValue>,
    site: Site,
    reporter: &mut Reporter,
) -> Option<String> {
    let token = value
        .and_then(|value| value.literal())
        .and_then(|literal| literal.string_lit_token());
    let Some(token) = token else {
        reporter.error(
            DiagCode::FORM_101,
            site,
            "expected `deprecated = \"reason\"`, a string literal (rsdl reference §5)".to_string(),
        );
        return None;
    };
    ridl_syntax::string_value(token.text()).ok()
}

/// The name a single-literal value holds — `solo`, `PLATFORM` — or `None` for
/// a list, a number, a string, or a negated name.
fn bare_name(value: &ast::AttrValue) -> Option<String> {
    let literal = value.literal()?;
    if literal.minus_token().is_some() {
        return None;
    }
    Some(literal.ident_token()?.text().to_string())
}

/// A value as written (rsdl §5: carried, never interpreted).
fn written(value: &ast::AttrValue) -> WrittenValue {
    if value.l_paren_token().is_some() {
        WrittenValue::List(value.values().map(|item| written(&item)).collect())
    } else {
        WrittenValue::Scalar(
            value
                .literal()
                .map(|literal| significant_text(literal.syntax()))
                .unwrap_or_default(),
        )
    }
}
