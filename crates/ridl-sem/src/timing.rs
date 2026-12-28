//! Timing resolution: parse and validate `@` annotations, apply the configured
//! default to untimed signals and events, and produce the resolved bounds the
//! IR carries (ridl language reference §9, general form §6.2, ADR-0008
//! decision 12).
//!
//! Durations convert to exact microseconds — the five duration suffixes ridl
//! §2.1 tabulates: `us`/`ms`/`s` scale by 1 / 1_000 / 1_000_000, and `min`/`h`
//! by 60_000_000 / 3_600_000_000.
//!
//! The lexer does **not** guarantee a whole-number duration: it merges an
//! `IntNumber` **or** a `FloatNumber` followed by a time atom into one
//! `Duration` token, so `1.5ms` and `0.0ms` reach this module. ridl §2.1 admits
//! only a positive integer followed by a time-unit suffix, so a fractional
//! literal is rejected here with a pointed FORM-102 — and its exact value is
//! still carried into the IR, because a bound that was *written* must never be
//! silently dropped (a dropped bound is an invisible contract change for the
//! `ridl diff` classifier). A bound is `None` only when it is genuinely absent,
//! as in the half-open `@[20ms..]`.
//!
//! Bound meaning is one generic rule (gf §6.2, ADR-0008 decision 1): `min` is
//! the rate floor, `max` the staleness bound. A strict period stores the same
//! value in both bounds; an explicit half-open range leaves the absent side
//! unset; an untimed signal or event resolves the configured default (RIDL-100)
//! so that "untimed" never survives past the parser (ridl §9.1) — the IR always
//! carries concrete bounds and a `default_applied` flag (ADR-0008 decision 12).
//!
//! `command` and `query` admit the range form only (ADR-0015 decisions 2, 3,
//! and 5): `min` is the call throttle and `max` the response bound. An RPC
//! with no written response bound is **warned, and defaulted** (RIDL-112,
//! ridl §9.3): it takes `max` from `[defaults].command_timing` or
//! `[defaults].query_timing`, or from the built-in `[..1s]` or `[..3s]`, and
//! the IR marks the bound `default_applied`. A default's `min` applies only to
//! an RPC with no annotation at all.

use num_bigint::BigInt;
use num_rational::BigRational;
use ridl_core::diag::{DiagCode, Diagnostic, FileId, Severity, Span};
use ridl_syntax::ast::{self, AstNode};
use rowan::TextRange;

use crate::scalar::ExactValue;

/// Whether a resolved timing is a strict period (`@Xms`) or a range (`@[..]`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TimingMode {
    StrictPeriodic,
    Range,
}

/// A resolved timing specification in exact microseconds (ridl §9, gf §6.2).
///
/// `min_us` is the rate floor and `max_us` the staleness bound. A strict period
/// stores the same value in both; an explicit half-open range leaves the absent
/// side `None`. `default_applied` marks a timing with at least one bound taken
/// from the configured default: an untimed signal or event (ADR-0008 decision
/// 12), or a command or query with no written response bound (ridl §9.3).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TimingSpec {
    pub mode: TimingMode,
    pub min_us: Option<ExactValue>,
    pub max_us: Option<ExactValue>,
    pub default_applied: bool,
}

/// The five ridl interaction kinds (ridl §4–§8). [`InteractionKind::Signal`]
/// and [`InteractionKind::Event`] carry timing and are defaulted when untimed;
/// [`InteractionKind::Command`] and [`InteractionKind::Query`] admit the range
/// form only (ADR-0015 decision 2) and take their response bound from the
/// default for their kind when none is written (ridl §9.3);
/// [`InteractionKind::Fixed`] carries none.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum InteractionKind {
    Signal,
    Event,
    Command,
    Query,
    Fixed,
}

/// The built-in default timing `[100ms..1000ms]` (ridl §9.1) — the fallback
/// applied to untimed signals and events when no `[defaults].timing` is
/// configured.
pub fn builtin_default_timing() -> TimingSpec {
    parse_default_timing("[100ms..1000ms]")
        .expect("the built-in default `[100ms..1000ms]` is a valid range")
}

/// Parses a `[defaults].timing` string such as `"[100ms..1000ms]"` into a
/// resolved range default (ridl §9.1). The default is always an explicit range
/// with both bounds set, so the applied default always carries concrete,
/// ordered, positive bounds — a half-open, zero, negative, or reversed default
/// is rejected. On any malformed input the returned string is the reason the
/// checker renders under MANI-009.
pub fn parse_default_timing(text: &str) -> Result<TimingSpec, String> {
    parse_default_range(text, true)
}

/// The built-in response bound `[..1s]` for an untimed command.
pub fn builtin_command_timing() -> TimingSpec {
    parse_rpc_default_timing("[..1s]").expect("the built-in default `[..1s]` is a valid range")
}

/// The built-in response bound `[..3s]` for an untimed query.
pub fn builtin_query_timing() -> TimingSpec {
    parse_rpc_default_timing("[..3s]").expect("the built-in default `[..3s]` is a valid range")
}

/// Parses a `[defaults].command_timing` or `[defaults].query_timing` string.
/// Accepts `[..max]` and `[min..max]`; rejects `[min..]`, because a
/// response-bound default must set a maximum. Every other rejection matches
/// [`parse_default_timing`].
pub fn parse_rpc_default_timing(text: &str) -> Result<TimingSpec, String> {
    parse_default_range(text, false)
}

/// The shared parser of a configured default range. When `require_min` is
/// true both bounds must be present; otherwise only the maximum must be.
fn parse_default_range(text: &str, require_min: bool) -> Result<TimingSpec, String> {
    let trimmed = text.trim();
    let inner = trimmed
        .strip_prefix('[')
        .and_then(|rest| rest.strip_suffix(']'))
        .ok_or_else(|| {
            format!("expected a bracketed range like `[100ms..1000ms]`, found `{text}`")
        })?;
    let (min_text, max_text) = inner
        .split_once("..")
        .ok_or_else(|| format!("expected `min..max`, found `{text}`"))?;
    let min_text = min_text.trim();
    let max_text = max_text.trim();
    if require_min && (min_text.is_empty() || max_text.is_empty()) {
        return Err(format!(
            "the default timing must set both bounds, e.g. `[100ms..1000ms]`, found `{text}`"
        ));
    }
    if max_text.is_empty() {
        return Err(format!(
            "a response-bound default must set a maximum, e.g. `[..1s]`, found `{text}`"
        ));
    }
    // A configured default must be whole-number durations too (ridl §2.1); a
    // fractional bound is rejected here rather than carried, because a manifest
    // value has no source span to report a per-bound FORM-102 against.
    let min = if min_text.is_empty() {
        None
    } else {
        Some(whole_bound(min_text)?)
    };
    let max = whole_bound(max_text)?;
    if min.as_ref().is_some_and(|min| !is_positive(min)) || !is_positive(&max) {
        return Err(format!(
            "a timing bound must be greater than zero, found `{text}`"
        ));
    }
    if min.as_ref().is_some_and(|min| *min > max) {
        return Err(format!(
            "the lower bound exceeds the upper bound in `{text}`"
        ));
    }
    Ok(TimingSpec {
        mode: TimingMode::Range,
        min_us: min,
        max_us: Some(max),
        default_applied: false,
    })
}

/// Resolves one interaction's timing to concrete bounds (ridl §9, ADR-0008
/// decision 12, ADR-0015 decisions 2–6).
///
/// `default` is the configured default for `kind`: `[defaults].timing` for a
/// signal or event, `[defaults].command_timing` for a command, and
/// `[defaults].query_timing` for a query, each with its built-in fallback.
///
/// For a `signal` or `event` the result is always `Some`: an explicit `@`
/// annotation is parsed and validated, and an untimed one resolves to `default`
/// (RIDL-100). For a `command` or `query` the result is always `Some` too: an
/// RPC with no annotation resolves to `default`, and a readable range with no
/// response bound keeps what was written and takes only `max` from `default`,
/// with `default_applied` set (ridl §9.3). An annotation the parser could not
/// read resolves differently by shape: a node with no range, such as `@fast`,
/// takes the whole `default`, its `min` included, and a range whose bounds
/// cannot be read takes only `max`. A range that keeps a readable minimum but
/// does not parse whole, such as `@[20ms..50xs]` or `@[20ms 50ms]`, keeps that
/// written `min` and takes only `max`, and RIDL-101 and RIDL-108 do not
/// compare the two, because the maximum the author wrote could not be read.
/// A range with a bound that drew FORM-102 is not compared either: the bound
/// keeps its value when it can be computed, but the literal is rejected first.
/// RIDL-112 covers what was not declared — no annotation at all, or the
/// half-open `@[min..]` — and stays quiet on an annotation the parser could
/// not read, whose only report is the parser's FORM-101. For `fixed` the
/// result is always `None` and no diagnostic is produced — the kind carries no
/// timing, and the structural checker already reports any annotation written
/// on it (RIDL-106).
///
/// Validity diagnostics carry `file` as their span source: RIDL-100 (default
/// applied, warning, anchored on `anchor` — the interaction that received the
/// default), RIDL-101 (lower bound exceeds upper), RIDL-102 (zero or negative
/// duration, or one above the largest duration of ridl §2.1), RIDL-103 (strict `@Xms` on a kind other than `signal`), RIDL-108
/// (`@[X..X]` equal bounds, warning), RIDL-112 (`command` or `query` with no
/// declared response bound, warning, anchored on `anchor`), and FORM-102 for a
/// duration literal that is not a whole number of time units (ridl §2.1). An
/// erroneous annotation still lowers its written bounds, so the IR reflects
/// the source honestly and no written bound is ever
/// silently unset.
pub fn resolve_timing(
    annot: Option<&ast::Timing>,
    kind: InteractionKind,
    default: &TimingSpec,
    file: FileId,
    anchor: TextRange,
) -> (Option<TimingSpec>, Vec<Diagnostic>) {
    if matches!(kind, InteractionKind::Fixed) {
        return (None, Vec::new());
    }

    let Some(annot) = annot else {
        return untimed(kind, default, file, anchor);
    };

    let mut diags = Vec::new();
    if let Some(range) = annot.range() {
        // An explicit range `@[min..max]`, `@[min..]`, or `@[..max]`. A written
        // bound always resolves through `bound_us`, so an illegal duration is
        // reported rather than silently unset; `None` means genuinely absent.
        let min_token = range.min();
        let max_token = range.max();
        let min = bound_us(min_token.as_ref(), file, &mut diags);
        let mut max = bound_us(max_token.as_ref(), file, &mut diags);
        // A written bound that drew FORM-102 keeps its value when the value can
        // be computed, so the IR reflects the source. The ordering checks
        // (RIDL-101 and RIDL-108) do not run on such a range: they would
        // report a consequence of a literal that is already rejected, and the
        // author has to rewrite that literal first. The checks on one bound
        // (RIDL-102) and RIDL-112 still run.
        let bound_rejected = diags.iter().any(|diag| diag.code == DiagCode::FORM_102);
        let node = range.syntax().text_range();
        // The written text of each bound, so every message below quotes the
        // annotation the author typed rather than the microseconds the IR
        // carries.
        let min_text = written(min_token.as_ref());
        let mut max_text = written(max_token.as_ref());
        // An RPC with no resolved response bound takes `max` from the default
        // for its kind (ridl §9.3). Only `max` is filled: a written `min` is
        // kept, and an absent `min` stays absent, because on an RPC `min` is a
        // call throttle that applies only when the author writes it. The
        // checks below then run on the completed range, so `@[2s..]` under a
        // `1s` default is the inverted range RIDL-101 reports.
        let mut default_applied = false;
        if matches!(kind, InteractionKind::Command | InteractionKind::Query) && max.is_none() {
            max = default.max_us.clone();
            if let Some(value) = &max {
                max_text = render_duration(value);
            }
            default_applied = true;
        }
        let zero = [
            (&min, &min_text, "rate floor"),
            (&max, &max_text, "staleness bound"),
        ]
        .into_iter()
        .find(|(value, _, _)| value.as_ref().is_some_and(is_zero));
        if let Some((_, text, role)) = zero {
            diags.push(error(
                DiagCode::RIDL_102,
                file,
                node,
                format!(
                    "the {role} is `{text}` — a timing bound is a duration greater than zero, \
                     because a bound of zero promises a publication with no delay at all \
                     (ridl §9.2)"
                ),
            ));
        }
        // A maximum the default supplied was never written, so RIDL-101 and
        // RIDL-108 below name the default as its source and ask for an
        // explicit maximum, instead of the signal wording that quotes the
        // annotation as if the author had typed both bounds.
        //
        // That message quotes `@[min..]`, which is true only when the range
        // parsed whole. A range that kept a readable minimum and then stopped
        // (`@[5s..10xs]`) or wrote no `..` (`@[5s 10s]`) already drew
        // FORM-101 and writes a maximum the parser could not read, so the
        // filled maximum is not compared with the minimum: the comparison
        // would be with a bound the author did not choose. The filled maximum
        // still lowers, as on any unreadable response bound.
        let parsed_whole = range_parsed_whole(annot, &range);
        let filled_max = default_applied && max.is_some();
        if let (Some(lo), Some(hi), false) = (&min, &max, bound_rejected) {
            if filled_max {
                let (code, severity, relation) = if lo > hi {
                    (DiagCode::RIDL_101, Severity::Error, "is longer than")
                } else {
                    (DiagCode::RIDL_108, Severity::Warning, "equals")
                };
                if parsed_whole && lo >= hi {
                    diags.push(diagnostic(
                        code,
                        severity,
                        file,
                        node,
                        format!(
                            "the call throttle `{min_text}` {relation} the default response \
                             bound `{max_text}` that this `{kind}` takes from \
                             `[defaults].{kind}_timing` or the built-in default, because \
                             `@[{min_text}..]` writes no maximum. Write an explicit maximum \
                             longer than the throttle, `@[{min_text}..max]` (ridl §9.3)",
                            kind = kind_noun(kind),
                        ),
                    ));
                }
            } else if lo > hi {
                diags.push(error(
                    DiagCode::RIDL_101,
                    file,
                    node,
                    format!(
                        "the rate floor `{min_text}` is longer than the staleness bound \
                         `{max_text}` — in `@[min..max]` the first bound is how often the value \
                         is published and the second how old it may get, so the first must not \
                         exceed the second (ridl §9.2)"
                    ),
                ));
            } else if lo == hi {
                let alternative = match kind {
                    InteractionKind::Signal => format!(
                        ", or write the strict period `@{min_text}` if the rate really is \
                         isochronous — that is a separate mode, not a spelling of this range"
                    ),
                    _ => String::new(),
                };
                diags.push(diagnostic(
                    DiagCode::RIDL_108,
                    Severity::Warning,
                    file,
                    node,
                    format!(
                        "the rate floor and the staleness bound are both `{min_text}` — a \
                         subscriber may then call the value stale the moment the next \
                         publication is due, leaving no margin for jitter. Widen the staleness \
                         bound{alternative} (ridl §9.2)"
                    ),
                ));
            }
        }
        // A half-open `@[min..]` on an RPC declares a throttle and no response
        // bound, so it warns exactly as a bare undecorated RPC does (ADR-0015
        // decision 4), and the message names the range the default completed.
        // The test is on the written token, not the resolved value: an
        // unreadable `max` already drew FORM-102 above and is a written bound,
        // not an undeclared one.
        //
        // The warning requires the literal spelling `@[min..]`: a written
        // `min`, an absent `max`, the `..` consumed into the range node, and
        // the range parsed to its closing `]`. Tokens enter these nodes only
        // where the grammar expects them, so the four legs together admit no
        // other source text — a duration stood before a consumed `..`, no
        // duration followed it, and the consumed `]` means the token after
        // the `..` was the bracket itself — and on that path none of the
        // parser's four FORM-101 sites in the annotation can have fired.
        // Every other shape — no bound token on either side (recovery from
        // `@[20xs..50ms]`, or `@[..]`), no closing `]` (`@[20ms..50xs]`), or
        // both bounds written with no `..` between them (`@[20ms 50ms]`) —
        // already drew FORM-101, and a bound that failed to parse is not a
        // bound the author declined to declare: `@[20xs..50ms]` and
        // `@[20ms 50ms]` each demonstrably write a `50ms` response bound, so
        // advising the author to declare one would advise on intent the
        // checker could not read. The package fails to compile on the
        // FORM-101 regardless, so no artifact or baseline can carry the
        // state.
        let spec = TimingSpec {
            mode: TimingMode::Range,
            min_us: min,
            max_us: max,
            default_applied,
        };
        if matches!(kind, InteractionKind::Command | InteractionKind::Query)
            && min_token.is_some()
            && max_token.is_none()
            && parsed_whole
        {
            diags.push(missing_response_bound(
                kind,
                &spec,
                Applied::MaxOnly,
                file,
                anchor,
            ));
        }
        (Some(spec), diags)
    } else if let Some(token) = annot.duration() {
        // Strict periodic `@Xms` — signal only (ridl §9). The period resolves
        // through `bound_us` so a fractional or unreadable literal is reported,
        // never dropped into an unbounded strict period.
        let value = bound_us(Some(&token), file, &mut diags);
        let node = annot.syntax().text_range();
        if value.as_ref().is_some_and(is_zero) {
            diags.push(error(
                DiagCode::RIDL_102,
                file,
                node,
                format!(
                    "the strict period is `{}` — a period is a duration greater than zero, \
                     because a period of zero promises a publication with no delay at all \
                     (ridl §9.2)",
                    token.text(),
                ),
            ));
        }
        // RIDL-103, widened from event-only by ADR-0015 decision 6: the
        // isochronous mode belongs to state alone, so a strict period is an
        // error on every kind but `signal`. (`fixed` returned above — it
        // carries no timing at all, which is RIDL-106.)
        if !matches!(kind, InteractionKind::Signal) {
            let (article, subject) = match kind {
                InteractionKind::Event => (
                    "an",
                    "an event reports occurrences that arrive when they arrive",
                ),
                _ => (
                    "a",
                    "a caller is not isochronous by contract (ADR-0015 decision 5)",
                ),
            };
            diags.push(error(
                DiagCode::RIDL_103,
                file,
                node,
                format!(
                    "the strict period `@{}` is not valid on {article} {} — a strict period is \
                     an isochronous publication rate, and {subject}. Write a range `@[min..max]` \
                     instead (ridl §9.2)",
                    token.text(),
                    kind_noun(kind),
                ),
            ));
        }
        let spec = TimingSpec {
            mode: TimingMode::StrictPeriodic,
            min_us: value.clone(),
            max_us: value,
            default_applied: false,
        };
        (Some(spec), diags)
    } else {
        // A degenerate `Timing` node with neither a duration nor a range (a
        // parse error, already reported as FORM-101). Every timed kind applies
        // the whole default for its kind, as for a member with no annotation,
        // so the IR still carries concrete bounds. On an RPC this includes the
        // default's `min`, unlike the range branch above, which takes only
        // `max`; the two differ only in a package that already fails to
        // compile on the FORM-101. An RPC draws no RIDL-112 here: the
        // annotation was written and could not be read, so the author may
        // well have declared a response bound (`@[20xs..50ms]` writes one,
        // though the parser leaves it a range node that the range branch
        // above handles), and the checker must not advise on
        // intent it could not read. The package fails to compile on the
        // FORM-101 regardless, so no artifact or baseline can carry this
        // state. (ADR-0015 decision 4 warns on a readable annotation with no
        // `max` — a malformed annotation has no readable `max` either way.)
        (Some(applied_default(default)), diags)
    }
}

/// An interaction with no `@` annotation at all.
///
/// A signal or event resolves the configured default (ridl §9.1); RIDL-100
/// warns and names the applied bounds, anchored on the interaction that
/// received the default so a package with many untimed interactions yields one
/// navigable warning each. A command or query resolves the default response
/// bound for its kind (ridl §9.3) — `[defaults].command_timing` or
/// `[defaults].query_timing`, or the built-in `[..1s]` or `[..3s]` — and
/// RIDL-112 warns and names the applied bounds.
fn untimed(
    kind: InteractionKind,
    default: &TimingSpec,
    file: FileId,
    anchor: TextRange,
) -> (Option<TimingSpec>, Vec<Diagnostic>) {
    match kind {
        InteractionKind::Signal | InteractionKind::Event => {
            let spec = applied_default(default);
            let diag = diagnostic(
                DiagCode::RIDL_100,
                Severity::Warning,
                file,
                anchor,
                format!(
                    "{} without a timing annotation — the default `@{}` is applied: it publishes \
                     no slower than the rate floor and a subscriber may treat a value older than \
                     the staleness bound as stale. Write the bounds this {} really promises \
                     (ridl §9.1)",
                    kind_noun(kind),
                    render_bounds(&spec),
                    kind_noun(kind),
                ),
            );
            (Some(spec), vec![diag])
        }
        _ => {
            let spec = applied_default(default);
            let diag = missing_response_bound(kind, &spec, Applied::Whole, file, anchor);
            (Some(spec), vec![diag])
        }
    }
}

/// How much of a `command` or `query`'s resolved timing came from the
/// default, which decides how RIDL-112 words what was applied.
#[derive(Clone, Copy)]
enum Applied {
    /// No annotation: the whole default range was applied.
    Whole,
    /// A half-open `@[min..]`: the written `min` is kept and only `max` came
    /// from the default.
    MaxOnly,
}

/// RIDL-112: a `command` or `query` with no declared response bound — no
/// annotation at all, or the half-open `@[min..]` that declares a throttle
/// only (ADR-0015 decisions 4 and 6). `spec` is the resolved timing, whose
/// `max` came from the default; `applied` says whether its `min` did too, so
/// the message never calls a written `min` the default. Warning; a profile may
/// escalate it, the same two-step §9.1 gives an untimed signal or event. A
/// missing `min` draws nothing — an unbounded call rate is the default every
/// RPC has today.
fn missing_response_bound(
    kind: InteractionKind,
    spec: &TimingSpec,
    applied: Applied,
    file: FileId,
    anchor: TextRange,
) -> Diagnostic {
    let responding = match kind {
        InteractionKind::Command => "acceptance (the §6.1 acknowledgment, not execution)",
        _ => "the reply",
    };
    let bounds = render_bounds(spec);
    let what = match applied {
        Applied::Whole => format!("the default `@{bounds}` is applied"),
        Applied::MaxOnly => format!(
            "the maximum `{max}` is taken from the default, giving `@{bounds}`",
            max = spec
                .max_us
                .as_ref()
                .map(render_duration)
                .unwrap_or_default(),
        ),
    };
    diagnostic(
        DiagCode::RIDL_112,
        Severity::Warning,
        file,
        anchor,
        format!(
            "{kind} without a declared response bound — {what}: the provider must settle \
             {responding} within the bound. Write `@[..max]` to declare the bound this {kind} \
             really promises (ridl §9.3)",
            kind = kind_noun(kind),
        ),
    )
}

/// The largest duration ridl accepts, in microseconds (ridl §2.1): the largest
/// value `ridl_rt::sample::Duration` holds.
const MAX_DURATION_US: i64 = i64::MAX;

/// Whether an exact microsecond value is above [`MAX_DURATION_US`].
pub(crate) fn exceeds_max_duration(value: &ExactValue) -> bool {
    value.0 > BigRational::from_integer(BigInt::from(MAX_DURATION_US))
}

/// What a diagnostic says about a duration literal above [`MAX_DURATION_US`].
pub(crate) fn above_max_duration(text: &str) -> String {
    format!(
        "duration `{text}` is above the largest duration, {MAX_DURATION_US} microseconds (ridl §2.1)"
    )
}

/// One bound of a configured `[defaults].timing`, required to be a whole
/// number of time units no larger than [`MAX_DURATION_US`] (ridl §2.1). The
/// error string becomes the MANI-009
/// reason.
fn whole_bound(text: &str) -> Result<ExactValue, String> {
    let duration = duration_us(text).ok_or_else(|| format!("invalid duration `{text}`"))?;
    if !duration.whole {
        return Err(format!(
            "duration `{text}` must be a whole number of us/ms/s/min/h"
        ));
    }
    if exceeds_max_duration(&duration.us) {
        return Err(above_max_duration(text));
    }
    Ok(duration.us)
}

/// The configured default, cloned and marked as applied (ridl §9.1).
fn applied_default(default: &TimingSpec) -> TimingSpec {
    TimingSpec {
        mode: TimingMode::Range,
        min_us: default.min_us.clone(),
        max_us: default.max_us.clone(),
        default_applied: true,
    }
}

/// One duration literal read from source: its exact microsecond value and
/// whether the written numeric part was a whole number.
///
/// The two are kept apart on purpose. ridl §2.1 admits only a positive integer
/// followed by a time-unit suffix, but the lexer merges a `FloatNumber` with a
/// time atom just as readily as an `IntNumber`, so `1.5ms` arrives here. Its
/// value is still exact (1.5ms is exactly 1500us), so the bound is carried and
/// the caller reports the illegal form — never a silent drop.
struct Duration {
    us: ExactValue,
    whole: bool,
}

/// Converts a duration literal (`"10ms"`, `"2s"`, `"100us"`, `"5min"`, `"1h"`)
/// to exact microseconds.
///
/// Returns `None` only for text that is not a decimal number followed by a
/// known duration suffix (ridl §2.1) — a genuinely unreadable token, which the
/// caller reports rather than dropping. A fractional literal parses and comes
/// back with `whole: false`; scaling is exact rational arithmetic, so no value
/// is rounded on the way in.
fn duration_us(text: &str) -> Option<Duration> {
    let text = text.trim();
    // `us` and `ms` end in `s`, so the two-letter atoms are matched before the
    // bare `s`; `min` before `s` for the same reason of longest-match first.
    let (digits, factor): (&str, u64) = if let Some(digits) = text.strip_suffix("us") {
        (digits, 1)
    } else if let Some(digits) = text.strip_suffix("ms") {
        (digits, 1_000)
    } else if let Some(digits) = text.strip_suffix("min") {
        (digits, 60_000_000)
    } else if let Some(digits) = text.strip_suffix('s') {
        (digits, 1_000_000)
    } else {
        let digits = text.strip_suffix('h')?;
        (digits, 3_600_000_000)
    };
    // `ExactValue::parse` accepts an integer or a decimal literal with an
    // optional leading `-` and rejects anything else (scientific notation, a
    // bare `.`). A source duration token never carries a sign, because the
    // lexer produces none; the caller that reads text with no lexer in front
    // of it — the configured default in `parse_default_timing` — rejects a
    // negative value itself.
    let value = ExactValue::parse(digits)?;
    let whole = !digits.contains('.');
    let micros = value.0 * BigRational::from_integer(BigInt::from(factor));
    Some(Duration {
        us: ExactValue(micros),
        whole,
    })
}

/// The exact microsecond value of a duration literal, for a caller that needs
/// the number and not the timing-annotation rules around it — the contract
/// evaluator (expr-core §7: durations are exact microsecond counts).
///
/// The unit table stays in one place rather than being duplicated: `1s`,
/// `1000ms`, and `1000000us` must be one value in the evaluator exactly as they
/// are in a timing annotation.
pub(crate) fn duration_literal_us(text: &str) -> Option<ExactValue> {
    duration_us(text).map(|duration| duration.us)
}

/// Resolves one written bound token to its exact microsecond value, reporting
/// an illegal duration against the token's own span.
///
/// A duration that is present but not a whole number of time units is FORM-102
/// (ridl §2.1 admits only a positive integer plus a suffix — the T5 precedent
/// for a construct the reference grammar does not admit, so no new RIDL code is
/// burned); a token that cannot be read at all is FORM-102 too. A duration
/// above [`MAX_DURATION_US`] is RIDL-102. In every case the
/// value is carried when it can be computed, so a bound that was written is
/// never silently unset — `None` here means the bound is genuinely absent.
fn bound_us(
    token: Option<&ridl_syntax::SyntaxToken>,
    file: FileId,
    diags: &mut Vec<Diagnostic>,
) -> Option<ExactValue> {
    let token = token?;
    let span = token.text_range();
    match duration_us(token.text()) {
        Some(duration) => {
            if !duration.whole {
                diags.push(error(
                    DiagCode::FORM_102,
                    file,
                    span,
                    format!(
                        "duration `{}` must be a whole number of us/ms/s/min/h (ridl §2.1)",
                        token.text(),
                    ),
                ));
            }
            if exceeds_max_duration(&duration.us) {
                diags.push(error(
                    DiagCode::RIDL_102,
                    file,
                    span,
                    above_max_duration(token.text()),
                ));
            }
            Some(duration.us)
        }
        None => {
            diags.push(error(
                DiagCode::FORM_102,
                file,
                span,
                format!("`{}` is not a valid duration (ridl §2.1)", token.text()),
            ));
            None
        }
    }
}

/// Whether an exact microsecond value is zero (RIDL-102).
fn is_zero(value: &ExactValue) -> bool {
    *value.0.numer() == BigInt::from(0)
}

/// Whether an exact microsecond value is strictly greater than zero. A
/// `BigRational`'s denominator is always positive, so the sign of the value is
/// the sign of its numerator.
fn is_positive(value: &ExactValue) -> bool {
    *value.0.numer() > BigInt::from(0)
}

/// Whether a range annotation parsed to its end: the `..` separator was
/// consumed into the range node and the closing `]` into the `Timing` node.
/// The parser consumes each exactly when it stands where the grammar expects
/// it, so a missing one marks a range whose parse failed midway (FORM-101).
/// In `@[20ms..50xs]` the unreadable upper bound is no `Duration` token, so
/// neither it nor the `]` behind it ever enters the node; in `@[20ms 50ms]`
/// the failed `..` leaves both written durations in the node with no
/// separator, so `max()` — which anchors on the `..` token — reads the
/// written `50ms` as absent.
fn range_parsed_whole(annot: &ast::Timing, range: &ast::TimingRange) -> bool {
    let has_token = |node: &ridl_syntax::SyntaxNode, kind: ridl_syntax::SyntaxKind| {
        node.children_with_tokens()
            .filter_map(|element| element.into_token())
            .any(|token| token.kind() == kind)
    };
    has_token(range.syntax(), ridl_syntax::SyntaxKind::DotDot)
        && has_token(annot.syntax(), ridl_syntax::SyntaxKind::RBracket)
}

/// The declaring keyword's noun for a diagnostic message.
fn kind_noun(kind: InteractionKind) -> &'static str {
    match kind {
        InteractionKind::Signal => "signal",
        InteractionKind::Event => "event",
        InteractionKind::Command => "command",
        InteractionKind::Query => "query",
        InteractionKind::Fixed => "fixed",
    }
}

/// The source text of a written bound token, or `…` when the bound is absent
/// (the half-open forms `@[20ms..]` and `@[..1s]`). Every timing message quotes
/// this rather than a microsecond count: microseconds are the IR's canonical
/// unit and appear in no `.ridl` file.
fn written(token: Option<&ridl_syntax::SyntaxToken>) -> String {
    token.map_or_else(|| "…".to_string(), |token| token.text().to_string())
}

/// Renders a resolved timing as `[<min>..<max>]` for a diagnostic message —
/// each bound as a duration literal, an unset bound rendered as an empty side.
fn render_bounds(spec: &TimingSpec) -> String {
    let render = |bound: &Option<ExactValue>| match bound {
        Some(value) => render_duration(value),
        None => String::new(),
    };
    format!("[{}..{}]", render(&spec.min_us), render(&spec.max_us))
}

/// Renders an exact microsecond count as a duration literal in the largest of
/// the five ridl §2.1 time units that divides it exactly: `100000` renders
/// `100ms` and `1000000` renders `1s`.
///
/// This is used only where nothing was written to echo — the default applied to
/// an untimed signal or event (RIDL-100) or to a command or query with no
/// written response bound (RIDL-112, and RIDL-101 on the range that default
/// completed), which comes from the package's `[defaults]` or from the
/// built-in fallback. The units are the ones a `.ridl` file and a
/// manifest are written in, so the message never answers in the canonical
/// microseconds only the IR carries. A value no larger unit divides exactly
/// renders in `us`: a whole count such as `1500` (`1500us`, since `1.5ms` is
/// not a legal duration under ridl §2.1) and a fractional microsecond alike.
fn render_duration(value: &ExactValue) -> String {
    for (suffix, factor) in [
        ("h", 3_600_000_000u64),
        ("min", 60_000_000),
        ("s", 1_000_000),
        ("ms", 1_000),
    ] {
        let scaled = &value.0 / BigRational::from_integer(BigInt::from(factor));
        if scaled.is_integer() {
            return format!("{}{suffix}", scaled.to_integer());
        }
    }
    format!("{}us", value.to_decimal_string())
}

/// Builds a timing [`Diagnostic`]; timing diagnostics carry no secondary labels
/// or fix-its.
fn diagnostic(
    code: DiagCode,
    severity: Severity,
    file: FileId,
    range: TextRange,
    message: String,
) -> Diagnostic {
    Diagnostic {
        code,
        severity,
        message,
        primary: Span { file, range },
        labels: Vec::new(),
        fixits: Vec::new(),
    }
}

/// Builds an error timing [`Diagnostic`].
fn error(code: DiagCode, file: FileId, range: TextRange, message: String) -> Diagnostic {
    diagnostic(code, Severity::Error, file, range, message)
}

#[cfg(test)]
mod tests {
    use super::*;
    use ridl_core::diag::SourceMap;
    use ridl_syntax::Profile;
    use ridl_syntax::ast::SourceFile;
    use rowan::TextSize;

    /// A throwaway [`FileId`] for the diagnostics under test.
    fn file_id() -> FileId {
        let mut map = SourceMap::new();
        map.file_id("t.ridl", "")
    }

    /// Parses one interaction declaration inside an interface and returns its
    /// timing annotation (every timed kind's timing accessor).
    fn annot(decl: &str) -> ast::Timing {
        annot_and_parse_codes(decl).0
    }

    /// Like [`annot`], but also returns the parser's diagnostic codes — for a
    /// malformed annotation, whose FORM-101 is the parser's report and never
    /// this module's.
    fn annot_and_parse_codes(decl: &str) -> (ast::Timing, Vec<&'static str>) {
        let src = format!("package p\ninterface I {{\n  {decl}\n}}\n");
        let parse = ridl_syntax::parse(&src, Profile::Ridl);
        let parse_codes = parse.errors().iter().map(|error| error.code).collect();
        let file = SourceFile::cast(parse.syntax()).expect("root is a SourceFile");
        let interface = file.interfaces().next().expect("one interface");
        let timing = match interface.members().next().expect("one member") {
            ast::InterfaceMember::Signal(signal) => signal.timing().expect("signal timing"),
            ast::InterfaceMember::Event(event) => event.timing().expect("event timing"),
            ast::InterfaceMember::Command(command) => command.timing().expect("command timing"),
            ast::InterfaceMember::Query(query) => query.timing().expect("query timing"),
            other => panic!("expected a timed interaction kind, got {other:?}"),
        };
        (timing, parse_codes)
    }

    fn us(text: &str) -> ExactValue {
        ExactValue::parse(text).expect("a valid decimal")
    }

    #[test]
    fn rpc_default_accepts_max_only() {
        let spec = parse_rpc_default_timing("[..1s]").expect("a max-only default");
        assert_eq!(spec.mode, TimingMode::Range);
        assert_eq!(spec.min_us, None);
        assert_eq!(spec.max_us, value_of("1s"));
    }

    #[test]
    fn rpc_default_accepts_both_bounds() {
        let spec = parse_rpc_default_timing("[10ms..1s]").expect("both bounds");
        assert_eq!(spec.min_us, value_of("10ms"));
        assert_eq!(spec.max_us, value_of("1s"));
    }

    #[test]
    fn rpc_default_rejects_min_only() {
        let reason = parse_rpc_default_timing("[10ms..]").expect_err("no maximum");
        assert!(reason.contains("maximum"), "{reason}");
    }

    #[test]
    fn rpc_default_rejects_what_the_signal_default_rejects() {
        for text in ["1s", "[1s]", "[..1.5s]", "[..0ms]", "[2s..1s]"] {
            assert!(parse_rpc_default_timing(text).is_err(), "{text}");
        }
    }

    #[test]
    fn rpc_default_rejects_a_zero_negative_or_fractional_min() {
        for text in ["[0ms..1s]", "[-5ms..1s]", "[1.5ms..1s]"] {
            assert!(parse_rpc_default_timing(text).is_err(), "{text}");
        }
    }

    #[test]
    fn builtin_rpc_defaults_are_one_and_three_seconds() {
        assert_eq!(builtin_command_timing().max_us, value_of("1s"));
        assert_eq!(builtin_query_timing().max_us, value_of("3s"));
        assert_eq!(builtin_command_timing().min_us, None);
        assert_eq!(builtin_query_timing().min_us, None);
    }

    fn codes(diags: &[Diagnostic]) -> Vec<&str> {
        diags.iter().map(|diag| diag.code.as_str()).collect()
    }

    /// [`resolve_timing`] with a throwaway file and anchor — the anchor is
    /// exercised through the checker, where a real interaction range exists.
    fn resolve(
        annot: Option<&ast::Timing>,
        kind: InteractionKind,
        default: &TimingSpec,
    ) -> (Option<TimingSpec>, Vec<Diagnostic>) {
        resolve_timing(
            annot,
            kind,
            default,
            file_id(),
            TextRange::empty(TextSize::from(0)),
        )
    }

    /// The exact microsecond value of a duration literal, ignoring whether it
    /// was written as a whole number.
    fn value_of(text: &str) -> Option<ExactValue> {
        duration_us(text).map(|duration| duration.us)
    }

    /// The largest duration is `i64::MAX` microseconds (ridl §2.1). Each unit
    /// is accepted at its largest whole count and refused one above it, in
    /// either bound of a range and in a strict period.
    #[test]
    fn a_bound_above_the_largest_duration_is_refused() {
        for (largest, above) in [
            ("9223372036854775807us", "9223372036854775808us"),
            ("9223372036854775ms", "9223372036854776ms"),
            ("9223372036854s", "9223372036855s"),
            ("153722867280min", "153722867281min"),
            ("2562047788h", "2562047789h"),
        ] {
            for (kind, form) in [
                (InteractionKind::Signal, "signal s : T @{}"),
                (InteractionKind::Signal, "signal s : T @[..{}]"),
                (InteractionKind::Signal, "signal s : T @[{}..]"),
                (InteractionKind::Event, "event e : T @[..{}]"),
                (InteractionKind::Query, "query q(): T @[..{}]"),
            ] {
                let accepted = annot(&form.replace("{}", largest));
                let (_, diags) = resolve(Some(&accepted), kind, &builtin_default_timing());
                assert!(!codes(&diags).contains(&"RIDL-102"), "{form} {largest}");
                let refused = annot(&form.replace("{}", above));
                let (_, diags) = resolve(Some(&refused), kind, &builtin_default_timing());
                assert!(codes(&diags).contains(&"RIDL-102"), "{form} {above}");
            }
        }
    }

    #[test]
    fn a_configured_default_above_the_largest_duration_is_refused() {
        assert!(parse_default_timing("[1ms..9223372036854775807us]").is_ok());
        assert!(parse_default_timing("[1ms..9223372036854775808us]").is_err());
        assert!(parse_rpc_default_timing("[..2562047788h]").is_ok());
        assert!(parse_rpc_default_timing("[..2562047789h]").is_err());
        assert!(parse_rpc_default_timing("[2562047789h..2562047790h]").is_err());
    }

    #[test]
    fn duration_conversions_are_exact_microseconds() {
        assert_eq!(value_of("10ms"), Some(us("10000")));
        assert_eq!(value_of("2s"), Some(us("2000000")));
        assert_eq!(value_of("100us"), Some(us("100")));
        assert_eq!(value_of("1s"), Some(us("1000000")));
        assert_eq!(value_of("5min"), Some(us("300000000")));
        assert_eq!(value_of("1h"), Some(us("3600000000")));
        assert!(value_of("fast").is_none());
        assert!(value_of("10").is_none(), "a bare number has no time unit");
    }

    #[test]
    fn fractional_durations_parse_exactly_but_are_flagged_not_whole() {
        // The lexer merges a FloatNumber with a time atom, so these reach the
        // module; the value is exact and `whole` marks the illegal form.
        let one_and_a_half_ms = duration_us("1.5ms").expect("parses");
        assert_eq!(one_and_a_half_ms.us, us("1500"));
        assert!(!one_and_a_half_ms.whole);

        let two_and_a_half_s = duration_us("2.5s").expect("parses");
        assert_eq!(two_and_a_half_s.us, us("2500000"));
        assert!(!two_and_a_half_s.whole);

        // A fractional microsecond stays exact rather than rounding.
        assert_eq!(duration_us("1.5us").expect("parses").us, us("1.5"));

        assert!(duration_us("10ms").expect("parses").whole);
    }

    #[test]
    fn strict_periodic_stores_the_period_in_both_bounds() {
        let (spec, diags) = resolve(
            Some(&annot("signal s : Speed @10ms")),
            InteractionKind::Signal,
            &builtin_default_timing(),
        );
        assert!(
            diags.is_empty(),
            "a valid strict period is clean: {diags:?}"
        );
        let spec = spec.expect("a signal always resolves timing");
        assert_eq!(spec.mode, TimingMode::StrictPeriodic);
        assert_eq!(spec.min_us, Some(us("10000")));
        assert_eq!(spec.max_us, Some(us("10000")));
        assert!(!spec.default_applied);
    }

    #[test]
    fn half_open_range_leaves_the_absent_side_unset() {
        let (spec, diags) = resolve(
            Some(&annot("signal s : Speed @[20ms..]")),
            InteractionKind::Signal,
            &builtin_default_timing(),
        );
        assert!(diags.is_empty(), "a half-open range is clean: {diags:?}");
        let spec = spec.expect("resolved");
        assert_eq!(spec.mode, TimingMode::Range);
        assert_eq!(spec.min_us, Some(us("20000")));
        assert_eq!(spec.max_us, None, "the absent upper bound stays unset");
    }

    /// Every timing message quotes the durations the author wrote, and none
    /// answers in the microseconds the IR canonicalises to.
    ///
    /// The assertion is on the written text, not merely on "some number":
    /// `@[100ms..50ms]` used to render `timing lower bound 100000us exceeds the
    /// upper bound 50000us`, which is a true statement about a unit that
    /// appears in no `.ridl` file. A message that regressed to microseconds
    /// would still name two bounds and still carry RIDL-101, so the code
    /// assertion alone cannot see it.
    fn assert_written_units(message: &str, quoted: &[&str]) {
        for text in quoted {
            assert!(
                message.contains(&format!("`{text}`")),
                "the message must quote the written duration `{text}`: {message}",
            );
        }
        // A digit followed by `us`, with or without a space between them, is a
        // microsecond count. Looking for the bare substring `us` would match
        // `because`; requiring the digit to be adjacent would miss `500000 us`.
        //
        // Adding a row whose *written* bound is in microseconds — `@[500us..1s]`
        // is legal under ridl §2.1 — makes this fire on a message that is
        // correctly echoing the author. That is the cost of the check being
        // textual rather than knowing which numbers came from the source; no
        // call site does it today, and a row that needs to should assert the
        // quoted bounds and skip this helper rather than weaken it.
        let micros = message.match_indices("us").any(|(at, _)| {
            message[..at]
                .trim_end_matches(' ')
                .ends_with(|c: char| c.is_ascii_digit())
        });
        assert!(
            !micros,
            "the message must not answer in canonical microseconds: {message}",
        );
    }

    /// A bound that draws FORM-102 is reported once. The ordering check does not
    /// run on it, so no RIDL-101 or RIDL-108 follows from a rejected literal.
    #[test]
    fn form_102_bound_draws_no_ordering_diagnostic() {
        for (kind, decl) in [
            (InteractionKind::Signal, "signal s : Speed @[5s..10.5ms]"),
            (InteractionKind::Query, "query q(): Speed @[5s..10.5ms]"),
            (InteractionKind::Query, "query q(): Speed @[10.5s..5ms]"),
            (InteractionKind::Signal, "signal s : Speed @[1.5s..1500ms]"),
        ] {
            let (_, diags) = resolve(Some(&annot(decl)), kind, &builtin_default_timing());
            assert_eq!(codes(&diags), vec!["FORM-102"], "{decl}");
        }
    }

    /// The skip covers a range whose maximum the default supplied and a
    /// bound beside RIDL-102 and RIDL-112, so each branch of the ordering
    /// check and each neighbouring diagnostic is pinned.
    #[test]
    fn form_102_bound_beside_other_timing_diagnostics() {
        // A rejected minimum with no written maximum on an RPC: the default
        // maximum is not compared with it, and RIDL-112 still warns.
        for decl in ["query q(): Speed @[10.5s..]", "query q(): Speed @[3.0s..]"] {
            let (_, diags) = resolve(
                Some(&annot(decl)),
                InteractionKind::Query,
                &builtin_query_timing(),
            );
            assert_eq!(codes(&diags), vec!["FORM-102", "RIDL-112"], "{decl}");
        }
        // RIDL-102 is a property of one bound, so it still runs.
        let (_, diags) = resolve(
            Some(&annot("signal s : Speed @[1.5ms..0ms]")),
            InteractionKind::Signal,
            &builtin_default_timing(),
        );
        assert_eq!(codes(&diags), vec!["FORM-102", "RIDL-102"]);
        // The zero bound is itself the rejected literal.
        let (_, diags) = resolve(
            Some(&annot("signal s : Speed @[0.0ms..5ms]")),
            InteractionKind::Signal,
            &builtin_default_timing(),
        );
        assert_eq!(codes(&diags), vec!["FORM-102", "RIDL-102"]);
    }

    #[test]
    fn ridl_101_lower_bound_exceeds_upper() {
        let (_, diags) = resolve(
            Some(&annot("signal s : Speed @[100ms..50ms]")),
            InteractionKind::Signal,
            &builtin_default_timing(),
        );
        assert_eq!(codes(&diags), vec!["RIDL-101"]);
        assert_written_units(&diags[0].message, &["100ms", "50ms"]);
        assert!(
            diags[0].message.contains("rate floor") && diags[0].message.contains("staleness bound"),
            "the message names both bounds by their role: {}",
            diags[0].message,
        );
    }

    #[test]
    fn ridl_102_zero_duration() {
        let (_, strict) = resolve(
            Some(&annot("signal s : Speed @0ms")),
            InteractionKind::Signal,
            &builtin_default_timing(),
        );
        assert_eq!(codes(&strict), vec!["RIDL-102"]);
        assert_written_units(&strict[0].message, &["0ms"]);
        assert!(
            strict[0].message.contains("strict period"),
            "the strict-period spelling is named as such: {}",
            strict[0].message,
        );

        let (_, ranged) = resolve(
            Some(&annot("signal s : Speed @[0ms..100ms]")),
            InteractionKind::Signal,
            &builtin_default_timing(),
        );
        assert_eq!(codes(&ranged), vec!["RIDL-102"]);
        assert_written_units(&ranged[0].message, &["0ms"]);
        assert!(
            ranged[0].message.contains("rate floor"),
            "the offending bound is named, not just the annotation: {}",
            ranged[0].message,
        );

        // The zero on the far side is reported against *its* role, so the
        // message never mislabels which bound the author must fix. The
        // inversion is reported too — `100ms > 0ms` — which is why the codes
        // are two here and not one.
        let (_, upper) = resolve(
            Some(&annot("signal s : Speed @[100ms..0ms]")),
            InteractionKind::Signal,
            &builtin_default_timing(),
        );
        assert_eq!(codes(&upper), vec!["RIDL-102", "RIDL-101"]);
        assert!(
            upper[0].message.contains("staleness bound") && upper[0].message.contains("`0ms`"),
            "the upper bound is the zero one here: {}",
            upper[0].message,
        );
    }

    #[test]
    fn ridl_103_strict_periodic_on_event() {
        let (spec, diags) = resolve(
            Some(&annot("event e : Speed @10ms")),
            InteractionKind::Event,
            &builtin_default_timing(),
        );
        assert_eq!(codes(&diags), vec!["RIDL-103"]);
        assert_written_units(&diags[0].message, &["@10ms"]);
        assert!(
            diags[0].message.contains("@[min..max]"),
            "the message names the spelling an event does take: {}",
            diags[0].message,
        );
        // The written bounds still lower honestly.
        assert_eq!(spec.expect("resolved").min_us, Some(us("10000")));
    }

    #[test]
    fn ridl_108_equal_range_bounds_warn() {
        let (_, diags) = resolve(
            Some(&annot("signal s : Speed @[30ms..30ms]")),
            InteractionKind::Signal,
            &builtin_default_timing(),
        );
        assert_eq!(codes(&diags), vec!["RIDL-108"]);
        assert_eq!(diags[0].severity, Severity::Warning);
        assert_written_units(&diags[0].message, &["30ms"]);
        // A signal is the one kind that has a strict period to offer, so it is
        // the one kind whose message offers it (ridl §9.2: a strict period is a
        // separate mode, admitted on signals only).
        assert!(
            diags[0].message.contains("`@30ms`"),
            "a signal is offered the strict period: {}",
            diags[0].message,
        );

        let (_, on_event) = resolve(
            Some(&annot("event e : Speed @[30ms..30ms]")),
            InteractionKind::Event,
            &builtin_default_timing(),
        );
        assert_eq!(codes(&on_event), vec!["RIDL-108"]);
        assert!(
            !on_event[0].message.contains("@30ms"),
            "an event has no strict period to be offered: {}",
            on_event[0].message,
        );
    }

    #[test]
    fn ridl_100_untimed_signal_applies_the_default_and_names_the_bounds() {
        let default = parse_default_timing("[50ms..2s]").expect("a valid default");
        let (spec, diags) = resolve(None, InteractionKind::Signal, &default);
        assert_eq!(codes(&diags), vec!["RIDL-100"]);
        assert_eq!(diags[0].severity, Severity::Warning);
        // The warning names the applied bounds as durations. Nothing was
        // written to echo here — the default comes from the manifest or the
        // built-in fallback — so the bounds are rendered in the units a
        // `[defaults].timing` is written in, never in canonical microseconds.
        assert_written_units(&diags[0].message, &[]);
        assert!(
            diags[0].message.contains("`@[50ms..2s]`"),
            "RIDL-100 must name the applied bounds as durations, got {:?}",
            diags[0].message,
        );
        let spec = spec.expect("a signal always resolves timing");
        assert!(spec.default_applied, "the applied default is flagged");
        assert_eq!(spec.min_us, Some(us("50000")));
        assert_eq!(spec.max_us, Some(us("2000000")));
    }

    /// [`render_duration`] picks the largest unit that divides the value
    /// exactly, so an applied default reads the way a manifest is written.
    #[test]
    fn durations_render_in_the_largest_exact_unit() {
        for (micros, rendered) in [
            ("1", "1us"),
            ("1500", "1500us"),
            ("100000", "100ms"),
            ("1000000", "1s"),
            ("1500000", "1500ms"),
            ("60000000", "1min"),
            ("3600000000", "1h"),
            ("7200000000", "2h"),
            // No unit divides a fractional microsecond, which only a rejected
            // literal (`@1.5us`) produces; it falls back rather than rounding.
            ("1.5", "1.5us"),
        ] {
            assert_eq!(render_duration(&us(micros)), rendered, "{micros}us");
        }
    }

    #[test]
    fn fixed_carries_no_timing() {
        let (spec, diags) = resolve(None, InteractionKind::Fixed, &builtin_default_timing());
        assert_eq!(spec, None, "fixed carries no timing");
        assert!(diags.is_empty(), "fixed produces no timing diagnostic");
    }

    // --- RPC bounds (ADR-0015 decisions 2–6) ------------------------

    /// The range form resolves on a command and a query exactly as it does on
    /// a signal: `min` is the call throttle, `max` the response bound, and a
    /// range with both bounds written takes nothing from the default
    /// (ADR-0015 decisions 2 and 3).
    #[test]
    fn rpc_range_resolves_both_bounds_clean() {
        for (decl, kind) in [
            (
                "command setTarget(speed: Speed) @[20ms..50ms]",
                InteractionKind::Command,
            ),
            (
                "query getSpeed(): Speed @[20ms..50ms]",
                InteractionKind::Query,
            ),
        ] {
            let (spec, diags) = resolve(Some(&annot(decl)), kind, &builtin_default_timing());
            assert!(diags.is_empty(), "{kind:?} range is clean: {diags:?}");
            let spec = spec.expect("a written annotation resolves");
            assert_eq!(spec.mode, TimingMode::Range);
            assert_eq!(spec.min_us, Some(us("20000")));
            assert_eq!(spec.max_us, Some(us("50000")));
            assert!(!spec.default_applied, "a written range is not defaulted");
        }
    }

    /// `@[..100ms]` declares a response bound and no throttle — a missing
    /// `min` draws nothing (ADR-0015 decision 4).
    #[test]
    fn rpc_half_open_response_bound_only_warns_nothing() {
        let (spec, diags) = resolve(
            Some(&annot("query getSpeed(): Speed @[..100ms]")),
            InteractionKind::Query,
            &builtin_default_timing(),
        );
        assert!(diags.is_empty(), "a missing throttle is clean: {diags:?}");
        let spec = spec.expect("resolved");
        assert_eq!(spec.min_us, None);
        assert_eq!(spec.max_us, Some(us("100000")));
    }

    /// `@[20ms..]` declares a throttle and no response bound, so it warns
    /// exactly as a bare undecorated RPC does (ADR-0015 decision 4), and the
    /// message names the range the default completed.
    #[test]
    fn rpc_half_open_throttle_only_draws_ridl_112() {
        let (spec, diags) = resolve(
            Some(&annot("query getSpeed(): Speed @[20ms..]")),
            InteractionKind::Query,
            &builtin_query_timing(),
        );
        assert_eq!(codes(&diags), vec!["RIDL-112"]);
        assert_eq!(diags[0].severity, Severity::Warning);
        assert!(
            diags[0].message.contains("`@[20ms..3s]`"),
            "the message names the completed range: {}",
            diags[0].message,
        );
        // Only the maximum came from the default; the written `20ms` did not.
        assert!(
            diags[0]
                .message
                .contains("the maximum `3s` is taken from the default"),
            "the message names what the default supplied: {}",
            diags[0].message,
        );
        assert!(
            !diags[0].message.contains("the default `@[20ms"),
            "the written minimum is not called the default: {}",
            diags[0].message,
        );
        // The written throttle still lowers honestly.
        let spec = spec.expect("resolved");
        assert_eq!(spec.min_us, Some(us("20000")));
        assert_eq!(spec.max_us, value_of("3s"), "max comes from the default");
        assert!(spec.default_applied);
    }

    /// A bare command or query draws RIDL-112 and resolves the built-in
    /// default for its kind; the message names the bounds applied.
    #[test]
    fn rpc_without_annotation_draws_ridl_112_naming_the_default() {
        for (kind, default, rendered) in [
            (
                InteractionKind::Command,
                builtin_command_timing(),
                "`@[..1s]`",
            ),
            (InteractionKind::Query, builtin_query_timing(), "`@[..3s]`"),
        ] {
            let (spec, diags) = resolve(None, kind, &default);
            let spec = spec.expect("an untimed RPC resolves the default");
            assert_eq!(spec.max_us, default.max_us, "{kind:?}");
            assert!(spec.default_applied, "{kind:?}");
            assert_eq!(codes(&diags), vec!["RIDL-112"]);
            assert_eq!(diags[0].severity, Severity::Warning);
            assert!(
                diags[0]
                    .message
                    .contains(&format!("the default {rendered} is applied")),
                "{kind:?}: the message names the applied bounds: {}",
                diags[0].message,
            );
        }
        // The command message derives responding as acceptance, not execution
        // (ridl §6.1, ADR-0015 decision 3).
        let (_, on_command) = resolve(None, InteractionKind::Command, &builtin_command_timing());
        assert!(
            on_command[0].message.contains("acceptance") && on_command[0].message.contains("§6.1"),
            "a command's bound is acceptance: {}",
            on_command[0].message,
        );
        let (_, on_query) = resolve(None, InteractionKind::Query, &builtin_query_timing());
        assert!(
            on_query[0].message.contains("the reply"),
            "a query's bound is the reply: {}",
            on_query[0].message,
        );
    }

    /// RIDL-112 stops at what was written: an RPC with no annotation warns, a
    /// half-open `@[min..]` warns, and an annotation the parser could not read
    /// warns nothing — the boundary pinned from both sides.
    ///
    /// The unreadable spellings each draw FORM-101 from the parser, and that
    /// is where their reporting ends. `@[20xs..50ms]` demonstrably writes a
    /// `50ms` response bound, so advising the author to declare one would
    /// advise on intent the checker could not read; and the package fails to
    /// compile on the FORM-101 regardless, so no artifact or baseline can
    /// carry the state. ADR-0015 decision 4 is undisturbed: its warning is
    /// about `max`, and a malformed annotation has no readable `max` either
    /// way.
    #[test]
    fn ridl_112_warns_on_undeclared_bounds_and_not_on_unreadable_ones() {
        // No annotation at all — warned, and defaulted.
        let (spec, bare) = resolve(None, InteractionKind::Query, &builtin_query_timing());
        assert!(spec.expect("defaulted").default_applied);
        assert_eq!(codes(&bare), vec!["RIDL-112"]);

        // A readable range that declares a throttle and no response bound.
        let (_, half_open) = resolve(
            Some(&annot("query getSpeed(): Speed @[20ms..]")),
            InteractionKind::Query,
            &builtin_query_timing(),
        );
        assert_eq!(codes(&half_open), vec!["RIDL-112"]);

        // An annotation that was written and could not be read: a `Timing`
        // node with neither duration nor range, a range with no bound token
        // on either side, a range whose parse stopped before the closing
        // `]`, and a range with both bounds written and no `..` between them
        // — one spelling for each degenerate shape the parser leaves.
        // The third column is the `min` the range keeps: a readable minimum
        // before the point where the parse stopped stays written.
        for (decl, kind, min) in [
            (
                "query getSpeed(): Speed @fast",
                InteractionKind::Query,
                None,
            ),
            (
                "command setTarget(p: Speed) @[20xs..50ms]",
                InteractionKind::Command,
                None,
            ),
            (
                "query getSpeed(): Speed @[20ms..50xs]",
                InteractionKind::Query,
                Some("20ms"),
            ),
            (
                "query getSpeed(): Speed @[20ms 50ms]",
                InteractionKind::Query,
                Some("20ms"),
            ),
        ] {
            let (timing, parse_codes) = annot_and_parse_codes(decl);
            assert!(
                parse_codes.contains(&"FORM-101"),
                "{decl} still draws its FORM-101, got {parse_codes:?}",
            );
            let default = builtin_query_timing();
            let (spec, diags) = resolve(Some(&timing), kind, &default);
            assert_eq!(
                codes(&diags),
                Vec::<&str>::new(),
                "{decl}: an unreadable annotation is FORM-101's alone",
            );
            // Suppressing the warning did not stop the default: the
            // unreadable response bound lowers the default's `max`, marked
            // as applied, the same fallback a malformed signal timing takes.
            let spec = spec.expect("a malformed annotation still resolves");
            assert_eq!(spec.max_us, default.max_us, "{decl}: max from the default");
            assert_eq!(spec.min_us, min.and_then(value_of), "{decl}: min");
            assert!(spec.default_applied, "{decl}: the default is applied");
        }
    }

    // --- RPC default response bound (ridl §9.3) ---------------------

    /// What an RPC annotation the parser could not read takes from the
    /// default, with a default that has a minimum. A `Timing` node with no
    /// range takes the whole default, its `min` included. A range whose
    /// bound tokens the parser dropped is a range with neither bound, so it
    /// takes only `max`, and no call throttle appears. A range that keeps a
    /// readable minimum but did not parse whole keeps that minimum and takes
    /// only `max`; the completed range draws no RIDL-101 or RIDL-108 even
    /// when the minimum is longer than or equal to the default's `max`.
    #[test]
    fn unreadable_rpc_annotation_takes_from_the_default_what_the_parser_left_unwritten() {
        let default = parse_rpc_default_timing("[10ms..1s]").expect("valid default");
        for (decl, kind, min) in [
            (
                "query getSpeed(): Speed @fast",
                InteractionKind::Query,
                Some("10ms"),
            ),
            (
                "command setTarget(p: Speed) @fast",
                InteractionKind::Command,
                Some("10ms"),
            ),
            (
                "query getSpeed(): Speed @[20xs..50ms]",
                InteractionKind::Query,
                None,
            ),
            (
                "command setTarget(p: Speed) @[20xs..50ms]",
                InteractionKind::Command,
                None,
            ),
            // A readable minimum longer than the default `max` (RIDL-101 on
            // a readable `@[5s..]`) and one equal to it (RIDL-108 on a
            // readable `@[1s..]`), each in a range that did not parse whole.
            (
                "command setTarget(p: Speed) @[5s..10xs]",
                InteractionKind::Command,
                Some("5s"),
            ),
            (
                "query getSpeed(): Speed @[5s 10s]",
                InteractionKind::Query,
                Some("5s"),
            ),
            (
                "command setTarget(p: Speed) @[1s..10xs]",
                InteractionKind::Command,
                Some("1s"),
            ),
            (
                "query getSpeed(): Speed @[1s 10s]",
                InteractionKind::Query,
                Some("1s"),
            ),
        ] {
            let (timing, parse_codes) = annot_and_parse_codes(decl);
            let (spec, diags) = resolve(Some(&timing), kind, &default);
            // FORM-101 from the parser is the only report: no RIDL-112, and
            // no RIDL-101 or RIDL-108 from the completed range.
            assert!(
                !parse_codes.is_empty() && parse_codes.iter().all(|code| *code == "FORM-101"),
                "{decl}: {parse_codes:?}"
            );
            assert_eq!(codes(&diags), Vec::<&str>::new(), "{decl}");
            let spec = spec.expect("a malformed annotation still resolves");
            assert_eq!(spec.min_us, min.and_then(value_of), "{decl}: min");
            assert_eq!(spec.max_us, value_of("1s"), "{decl}: max from the default");
            assert!(spec.default_applied, "{decl}");
        }
    }

    /// A readable zero minimum in an RPC range that did not parse whole still
    /// draws RIDL-102. The guard that keeps RIDL-101 and RIDL-108 off the
    /// completed range compares the minimum with a maximum the author did not
    /// write; the zero check is not under that guard. It reads the written
    /// minimum and the maximum the default supplied, finds the zero minimum,
    /// and the parser's FORM-101 does not replace it.
    #[test]
    fn ridl_102_on_a_readable_zero_minimum_in_a_range_that_did_not_parse_whole() {
        let default = parse_rpc_default_timing("[10ms..1s]").expect("valid default");
        for (decl, kind) in [
            (
                "command setTarget(p: Speed) @[0ms..10xs]",
                InteractionKind::Command,
            ),
            (
                "query getSpeed(): Speed @[0ms..10xs]",
                InteractionKind::Query,
            ),
        ] {
            let (timing, parse_codes) = annot_and_parse_codes(decl);
            assert!(
                !parse_codes.is_empty() && parse_codes.iter().all(|code| *code == "FORM-101"),
                "{decl}: {parse_codes:?}"
            );
            let (spec, diags) = resolve(Some(&timing), kind, &default);
            assert_eq!(codes(&diags), vec!["RIDL-102"], "{decl}");
            assert_written_units(&diags[0].message, &["0ms"]);
            let spec = spec.expect("a malformed annotation still resolves");
            assert_eq!(spec.min_us, value_of("0ms"), "{decl}: min");
            assert_eq!(spec.max_us, value_of("1s"), "{decl}: max from the default");
        }
    }

    /// Both RPC kinds, each with a sample declaration whose annotation the
    /// caller appends.
    const RPC_KINDS: [(&str, InteractionKind); 2] = [
        ("command setTarget(speed: Speed)", InteractionKind::Command),
        ("query getSpeed(): Speed", InteractionKind::Query),
    ];

    #[test]
    fn untimed_rpc_takes_the_default() {
        let default = parse_rpc_default_timing("[..1s]").expect("valid default");
        for (_, kind) in RPC_KINDS {
            let (spec, diags) = resolve(None, kind, &default);
            let spec = spec.expect("an untimed RPC resolves the default");
            assert_eq!(spec.max_us, value_of("1s"), "{kind:?}");
            assert_eq!(spec.min_us, None, "{kind:?}");
            assert!(spec.default_applied, "{kind:?}");
            assert_eq!(codes(&diags), vec!["RIDL-112"], "{kind:?}");
        }
    }

    #[test]
    fn untimed_rpc_takes_the_default_min_too() {
        let default = parse_rpc_default_timing("[10ms..1s]").expect("valid default");
        for (_, kind) in RPC_KINDS {
            let (spec, _) = resolve(None, kind, &default);
            let spec = spec.expect("resolved");
            assert_eq!(spec.min_us, value_of("10ms"), "{kind:?}");
            assert_eq!(spec.max_us, value_of("1s"), "{kind:?}");
        }
    }

    #[test]
    fn half_open_min_on_rpc_takes_max_from_the_default() {
        let default = parse_rpc_default_timing("[..1s]").expect("valid default");
        for (decl, kind) in RPC_KINDS {
            let decl = format!("{decl} @[20ms..]");
            let (spec, diags) = resolve(Some(&annot(&decl)), kind, &default);
            let spec = spec.expect("resolved");
            assert_eq!(spec.min_us, value_of("20ms"), "{kind:?}");
            assert_eq!(spec.max_us, value_of("1s"), "{kind:?}");
            assert!(spec.default_applied, "{kind:?}");
            assert_eq!(codes(&diags), vec!["RIDL-112"], "{kind:?}");
        }
    }

    #[test]
    fn max_only_on_rpc_ignores_the_default() {
        let default = parse_rpc_default_timing("[10ms..1s]").expect("valid default");
        for (decl, kind) in RPC_KINDS {
            let decl = format!("{decl} @[..5s]");
            let (spec, diags) = resolve(Some(&annot(&decl)), kind, &default);
            let spec = spec.expect("resolved");
            assert_eq!(spec.min_us, None, "{kind:?}: the default min is not used");
            assert_eq!(spec.max_us, value_of("5s"), "{kind:?}");
            assert!(!spec.default_applied, "{kind:?}");
            assert!(diags.is_empty(), "{kind:?}: {diags:?}");
        }
    }

    #[test]
    fn full_range_on_rpc_ignores_the_default() {
        let default = parse_rpc_default_timing("[10ms..1s]").expect("valid default");
        for (decl, kind) in RPC_KINDS {
            let decl = format!("{decl} @[1ms..20ms]");
            let (spec, diags) = resolve(Some(&annot(&decl)), kind, &default);
            let spec = spec.expect("resolved");
            assert_eq!(spec.min_us, value_of("1ms"), "{kind:?}");
            assert_eq!(spec.max_us, value_of("20ms"), "{kind:?}");
            assert!(!spec.default_applied, "{kind:?}");
            assert!(diags.is_empty(), "{kind:?}: {diags:?}");
        }
    }

    /// A written throttle above the default response bound is the same
    /// inverted range RIDL-101 reports on a written `@[2s..1s]`, checked on
    /// the range the default completed.
    #[test]
    fn half_open_min_above_the_default_max_is_ridl_101() {
        let default = parse_rpc_default_timing("[..1s]").expect("valid default");
        for (decl, kind) in RPC_KINDS {
            let decl = format!("{decl} @[2s..]");
            let (spec, diags) = resolve(Some(&annot(&decl)), kind, &default);
            let codes = codes(&diags);
            assert!(codes.contains(&"RIDL-101"), "{kind:?}: {codes:?}");
            assert!(codes.contains(&"RIDL-112"), "{kind:?}: {codes:?}");
            // The maximum was never written, so the message names the default
            // as its source and asks for an explicit maximum.
            let ridl_101 = diags
                .iter()
                .find(|diag| diag.code.as_str() == "RIDL-101")
                .expect("RIDL-101");
            let message = &ridl_101.message;
            let (noun, key) = match kind {
                InteractionKind::Command => ("`command`", "`[defaults].command_timing`"),
                _ => ("`query`", "`[defaults].query_timing`"),
            };
            assert!(
                message.contains("`2s`") && message.contains("default response bound `1s`"),
                "{kind:?}: {message}",
            );
            assert!(
                message.contains(noun) && message.contains(key),
                "{kind:?}: {message}"
            );
            assert!(message.contains("explicit maximum"), "{kind:?}: {message}");
            assert!(!message.contains("staleness"), "{kind:?}: {message}");
            assert!(
                message.contains("`2s` is longer than the default"),
                "{kind:?}: {message}"
            );
            assert!(
                message.contains(&format!("{key} or the built-in default")),
                "{kind:?}: {message}"
            );
            assert!(message.contains("`@[2s..max]`"), "{kind:?}: {message}");
            assert_eq!(ridl_101.severity, Severity::Error, "{kind:?}");
            let spec = spec.expect("resolved");
            assert_eq!(spec.min_us, value_of("2s"), "{kind:?}");
            assert_eq!(spec.max_us, value_of("1s"), "{kind:?}");
        }
    }

    /// A written throttle equal to the default response bound is the same
    /// degenerate range RIDL-108 reports on a written `@[1s..1s]`, checked on
    /// the range the default completed.
    #[test]
    fn half_open_min_equal_to_the_default_max_is_ridl_108() {
        let default = parse_rpc_default_timing("[..1s]").expect("valid default");
        for (decl, kind) in RPC_KINDS {
            let decl = format!("{decl} @[1s..]");
            let (spec, diags) = resolve(Some(&annot(&decl)), kind, &default);
            assert_eq!(codes(&diags), vec!["RIDL-108", "RIDL-112"], "{kind:?}");
            let message = &diags[0].message;
            let (noun, key) = match kind {
                InteractionKind::Command => ("`command`", "`[defaults].command_timing`"),
                _ => ("`query`", "`[defaults].query_timing`"),
            };
            assert!(
                message.contains("default response bound `1s`"),
                "{kind:?}: the message names the default as the source of the maximum: {message}",
            );
            assert!(
                message.contains(noun) && message.contains(key),
                "{kind:?}: {message}"
            );
            assert!(message.contains("explicit maximum"), "{kind:?}: {message}");
            assert!(!message.contains("staleness"), "{kind:?}: {message}");
            assert!(
                message.contains("`1s` equals the default"),
                "{kind:?}: the message names the relation: {message}"
            );
            assert!(
                message.contains(&format!("{key} or the built-in default")),
                "{kind:?}: {message}"
            );
            assert!(message.contains("`@[1s..max]`"), "{kind:?}: {message}");
            assert_eq!(diags[0].severity, Severity::Warning, "{kind:?}");
            let spec = spec.expect("resolved");
            assert_eq!(spec.min_us, value_of("1s"), "{kind:?}");
            assert_eq!(spec.max_us, value_of("1s"), "{kind:?}");
            assert!(spec.default_applied, "{kind:?}");
        }
    }

    /// Strict periodic stays signal-only: `@Xms` on a command or query is
    /// RIDL-103, widened from event-only (ADR-0015 decisions 5 and 6).
    #[test]
    fn ridl_103_strict_periodic_on_command_and_query() {
        for (decl, kind) in [
            (
                "command setTarget(speed: Speed) @10ms",
                InteractionKind::Command,
            ),
            ("query getSpeed(): Speed @10ms", InteractionKind::Query),
        ] {
            let (spec, diags) = resolve(Some(&annot(decl)), kind, &builtin_default_timing());
            assert_eq!(codes(&diags), vec!["RIDL-103"], "{kind:?}");
            assert!(
                diags[0].message.contains("not isochronous by contract"),
                "the message names the RPC reason: {}",
                diags[0].message,
            );
            // The written period still lowers honestly.
            assert_eq!(spec.expect("resolved").min_us, Some(us("10000")));
        }
    }

    /// RIDL-101, RIDL-102, and RIDL-108 apply to an RPC unchanged (ADR-0015
    /// decision 6).
    #[test]
    fn rpc_range_validity_rules_apply_unchanged() {
        let (_, inverted) = resolve(
            Some(&annot("query getSpeed(): Speed @[100ms..50ms]")),
            InteractionKind::Query,
            &builtin_default_timing(),
        );
        assert_eq!(codes(&inverted), vec!["RIDL-101"]);

        let (_, zero) = resolve(
            Some(&annot("command setTarget(speed: Speed) @[0ms..100ms]")),
            InteractionKind::Command,
            &builtin_default_timing(),
        );
        assert_eq!(codes(&zero), vec!["RIDL-102"]);

        for (decl, kind) in [
            (
                "query getSpeed(): Speed @[30ms..30ms]",
                InteractionKind::Query,
            ),
            (
                "command setTarget(speed: Speed) @[30ms..30ms]",
                InteractionKind::Command,
            ),
        ] {
            let (_, degenerate) = resolve(Some(&annot(decl)), kind, &builtin_default_timing());
            assert_eq!(codes(&degenerate), vec!["RIDL-108"], "{decl}");
            assert!(
                !degenerate[0].message.contains("@30ms"),
                "{decl}: an RPC has no strict period to be offered: {}",
                degenerate[0].message,
            );
        }
    }

    #[test]
    fn parse_default_timing_reads_bounds_and_rejects_garbage() {
        let spec = parse_default_timing("[50ms..2s]").expect("valid");
        assert_eq!(spec.min_us, Some(us("50000")));
        assert_eq!(spec.max_us, Some(us("2000000")));
        assert!(!spec.default_applied);

        assert!(parse_default_timing("fast").is_err(), "not a range");
        assert!(
            parse_default_timing("[100ms..]").is_err(),
            "half-open default"
        );
        assert!(parse_default_timing("[0ms..1s]").is_err(), "zero bound");
        assert!(parse_default_timing("[2s..1s]").is_err(), "reversed");

        // A fractional bound is not a legal duration (ridl §2.1) — MANI-009.
        assert!(
            parse_default_timing("[1.5ms..100ms]").is_err(),
            "fractional lower bound",
        );
        assert!(
            parse_default_timing("[0.0ms..100ms]").is_err(),
            "fractional zero lower bound",
        );
    }

    #[test]
    fn parse_default_timing_rejects_a_negative_bound() {
        // driftsys/ridl#356: `ExactValue::parse` accepts a leading `-`, so a
        // negative bound reads as a whole duration. A timing bound must be
        // greater than zero (ridl §2.1, RIDL-102), so the configured default
        // draws MANI-009 rather than reaching the IR. `[100ms..-1ms]` has only
        // its max bound negative (its min also exceeds its max, but the
        // positivity check runs first). A mutation that stops checking the
        // max bound for positivity would still reject it, through the order
        // check, so the test asserts the "greater than zero" reason: a check
        // for a rejection alone would not detect that mutation.
        for text in ["[-100ms..1000ms]", "[-2s..-1s]", "[100ms..-1ms]"] {
            let reason = parse_default_timing(text).expect_err(text);
            assert!(
                reason.contains("greater than zero"),
                "{text}: got `{reason}`",
            );
        }
    }

    // --- the T9 review regression: a written bound is never silently unset ---
    //
    // The lexer merges a FloatNumber with a time atom, so a fractional duration
    // reaches this module. It must draw a diagnostic AND still carry its exact
    // value: a dropped min/max is an invisible contract change for `ridl diff`,
    // and a strict period with both bounds unset is the shape ADR-0008 d12
    // forbids.

    #[test]
    fn fractional_strict_period_reports_and_keeps_its_bounds() {
        let (spec, diags) = resolve(
            Some(&annot("signal s : Speed @1.5ms")),
            InteractionKind::Signal,
            &builtin_default_timing(),
        );
        assert_eq!(codes(&diags), vec!["FORM-102"]);
        let spec = spec.expect("resolved");
        assert_eq!(spec.mode, TimingMode::StrictPeriodic);
        assert_eq!(spec.min_us, Some(us("1500")), "the period is carried");
        assert_eq!(spec.max_us, Some(us("1500")), "never left unset");
    }

    #[test]
    fn fractional_range_lower_bound_reports_and_keeps_the_rate_floor() {
        let (spec, diags) = resolve(
            Some(&annot("signal s : Speed @[1.5ms..100ms]")),
            InteractionKind::Signal,
            &builtin_default_timing(),
        );
        assert_eq!(codes(&diags), vec!["FORM-102"]);
        let spec = spec.expect("resolved");
        assert_eq!(
            spec.min_us,
            Some(us("1500")),
            "the rate floor must not be dropped",
        );
        assert_eq!(spec.max_us, Some(us("100000")));
    }

    #[test]
    fn fractional_range_upper_bound_reports_and_keeps_the_staleness_bound() {
        let (spec, diags) = resolve(
            Some(&annot("signal s : Speed @[20ms..2.5s]")),
            InteractionKind::Signal,
            &builtin_default_timing(),
        );
        assert_eq!(codes(&diags), vec!["FORM-102"]);
        let spec = spec.expect("resolved");
        assert_eq!(spec.min_us, Some(us("20000")));
        assert_eq!(
            spec.max_us,
            Some(us("2500000")),
            "the staleness bound must not be dropped",
        );
    }

    #[test]
    fn fractional_zero_duration_draws_both_form_102_and_ridl_102() {
        // `0.0ms` is both an illegal form and a zero value — it must not escape
        // the zero rule the way it did before the T9 review.
        let (spec, diags) = resolve(
            Some(&annot("signal s : Speed @0.0ms")),
            InteractionKind::Signal,
            &builtin_default_timing(),
        );
        assert!(
            codes(&diags).contains(&"RIDL-102"),
            "a zero duration must draw RIDL-102, got {:?}",
            codes(&diags),
        );
        assert!(
            codes(&diags).contains(&"FORM-102"),
            "a fractional literal must draw FORM-102, got {:?}",
            codes(&diags),
        );
        let spec = spec.expect("resolved");
        assert_eq!(spec.min_us, Some(us("0")), "the written zero is carried");
        assert_eq!(spec.max_us, Some(us("0")));
    }
}
