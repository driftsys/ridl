//! A float literal that clippy would report on the generated code: one close
//! to a constant of the standard library (`clippy::approx_constant`, deny by
//! default) or one with more digits than an `f64` holds
//! (`clippy::excessive_precision`). Such a literal stays as written and is
//! wrapped in a block that allows the lint on it alone, so the allow covers
//! every position that writes a literal. Every other literal is written bare.
//!
//! Every float of the generated code is an `f64`, so only the rules for `f64`
//! are read here. They are those of the clippy of the pinned toolchain, and
//! the tests compare them with it.

use proc_macro2::{Literal, TokenStream};
use quote::{format_ident, quote};

/// The constants `clippy::approx_constant` knows, each with the number of
/// characters a literal must exceed to be compared with it.
const CONSTANTS: &[(f64, usize)] = {
    use std::f64::consts::*;
    &[
        (E, 4),
        (FRAC_1_PI, 4),
        (FRAC_1_SQRT_2, 5),
        (FRAC_2_PI, 5),
        (FRAC_2_SQRT_PI, 5),
        (FRAC_PI_2, 5),
        (FRAC_PI_3, 5),
        (FRAC_PI_4, 5),
        (FRAC_PI_6, 5),
        (FRAC_PI_8, 5),
        (LN_2, 5),
        (LN_10, 5),
        (LOG2_E, 5),
        (LOG2_10, 5),
        (LOG10_E, 5),
        (LOG10_2, 5),
        (PI, 3),
        (SQRT_2, 5),
        (TAU, 3),
    ]
};

/// The lints clippy reports on the `f64` literal `text`, a sign allowed.
fn lints(text: &str) -> Vec<&'static str> {
    let text = text.strip_prefix('-').unwrap_or(text);
    let mut lints = Vec::new();
    let near_constant = CONSTANTS.iter().any(|&(constant, min_digits)| {
        text.len() > min_digits
            && (constant.to_string().starts_with(text)
                || text.parse() == Ok(constant)
                || text == format!("{constant:.*}", text.len() - 2))
    });
    if near_constant {
        lints.push("approx_constant");
    }
    if excessive_precision(text) {
        lints.push("excessive_precision");
    }
    lints
}

/// Whether `text` has more than the 15 digits an `f64` holds and the value
/// reads back as shorter text. A whole number written without an exponent is the subject
/// of another lint, one that is off unless a consumer turns it on.
fn excessive_precision(text: &str) -> bool {
    let digits = text
        .chars()
        .filter(|c| *c != '.')
        .take_while(|c| !matches!(c, 'e' | 'E'))
        .skip_while(|c| *c == '0')
        .count();
    if digits <= f64::DIGITS as usize {
        return false;
    }
    let Ok(value) = text.parse::<f64>() else {
        return false;
    };
    let (formatted, whole) = if text.contains('e') {
        (format!("{value:e}"), false)
    } else if text.contains('E') {
        (format!("{value:E}"), false)
    } else {
        (value.to_string(), value.fract() == 0.0)
    };
    !whole && formatted.len() < text.len()
}

/// `literal`, the tokens of the float literal spelled `text`, under an allow
/// for each lint it draws, or as it is when it draws none. The block is valid
/// in a `const` item.
pub(crate) fn allowed(text: &str, literal: TokenStream) -> TokenStream {
    let lints = lints(text);
    if lints.is_empty() {
        return literal;
    }
    let lints = lints.iter().map(|lint| format_ident!("{lint}"));
    quote! {{
        #[allow(#(clippy::#lints),*)]
        let __literal = #literal;
        __literal
    }}
}

/// The `f64`-suffixed literal of `value`, under [`allowed`].
pub(crate) fn f64_suffixed(value: f64) -> TokenStream {
    let literal = Literal::f64_suffixed(value);
    let text = literal.to_string();
    allowed(
        text.strip_suffix("f64").unwrap_or(&text),
        quote! { #literal },
    )
}

#[cfg(test)]
mod tests {
    use super::{CONSTANTS, allowed, lints};
    use std::collections::BTreeSet;
    use std::process::Command;

    /// Literals around every constant, cut and rounded at each length, and
    /// long literals that are close to none.
    fn literals() -> Vec<String> {
        let mut out = BTreeSet::new();
        for &(constant, _) in CONSTANTS {
            let exact = format!("{constant:.20}");
            for decimals in 1..=20 {
                out.insert(format!("{constant:.decimals$}"));
                out.insert(exact[..exact.find('.').unwrap() + 1 + decimals].to_string());
            }
        }
        for text in [
            "0.0",
            "0.5",
            "100.0",
            "0.1",
            "0.30000000000000004",
            "0.3333333333333333",
            "0.33333333333333333",
            "0.333333333333333333",
            "0.000000000000000001",
            "10.000000000000000001",
            "1234567890.1234567890",
            "9007199254740993.0",
            "100000000000000000000.0",
            "1.7976931348623157e308",
            "1.00000000000000000001e5",
            "1.0471975511965978",
            "1.1283791670955125",
            "12345678.901234567",
        ] {
            out.insert(text.to_string());
        }
        out.into_iter().collect()
    }

    /// Runs `clippy-driver` over `source` and returns its exit state and its
    /// diagnostics, one line each.
    fn clippy(source: &str, args: &[&str]) -> (bool, String) {
        let dir = tempfile::tempdir().expect("a temp dir is created");
        let path = dir.path().join("literals.rs");
        std::fs::write(&path, source).expect("the source is written");
        let output = Command::new("clippy-driver")
            .args(["--edition", "2021", "--crate-type", "lib"])
            .args(["--emit=metadata", "--error-format=short"])
            .args(args)
            .arg(&path)
            .current_dir(dir.path())
            .output()
            .expect("clippy-driver runs");
        (
            output.status.success(),
            String::from_utf8_lossy(&output.stderr).into_owned(),
        )
    }

    /// The predicate reports a literal exactly when clippy does.
    #[test]
    fn the_predicate_agrees_with_clippy() {
        let literals = literals();
        let source: String = literals
            .iter()
            .enumerate()
            .map(|(n, text)| format!("pub const C{n}: f64 = {text};\n"))
            .collect();
        let (_, text) = clippy(
            &source,
            &[
                "-W",
                "clippy::approx_constant",
                "-W",
                "clippy::excessive_precision",
            ],
        );
        let mut reported = BTreeSet::new();
        for line in text.lines() {
            let lint = if line.contains("approximate value of") {
                "approx_constant"
            } else if line.contains("excessive precision") {
                "excessive_precision"
            } else {
                continue;
            };
            let row: usize = line.split(':').nth(1).unwrap().parse().unwrap();
            reported.insert((literals[row - 1].clone(), lint));
        }
        let predicted: BTreeSet<_> = literals
            .iter()
            .flat_map(|text| lints(text).into_iter().map(|lint| (text.clone(), lint)))
            .collect();
        assert!(!reported.is_empty(), "{text}");
        let extra: Vec<_> = predicted.difference(&reported).collect();
        let missed: Vec<_> = reported.difference(&predicted).collect();
        assert!(
            extra.is_empty() && missed.is_empty(),
            "predicted and not reported: {extra:?}; reported and not predicted: {missed:?}"
        );
    }

    /// The wrapped literal draws nothing, in a `const` item too.
    #[test]
    fn a_wrapped_literal_draws_no_lint() {
        let source: String = literals()
            .iter()
            .enumerate()
            .map(|(n, text)| {
                let literal = allowed(text, text.parse().unwrap());
                format!(
                    "pub const C{n}: f64 = {literal};\n\
                     pub const N{n}: f64 = -{literal};\n\
                     pub fn f{n}(v: f64) -> bool {{ v < {literal} }}\n\
                     pub fn g{n}(v: f64) -> bool {{ if v > -{literal} {{ true }} else {{ v < {literal} }} }}\n"
                )
            })
            .collect();
        let (success, text) = clippy(&source, &["-D", "warnings"]);
        assert!(success, "{text}");
    }
}
