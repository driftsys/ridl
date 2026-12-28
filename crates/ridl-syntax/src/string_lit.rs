//! The value of a string literal (typl reference §2.6).

/// A piece of a string literal that the language does not accept: an escape it
/// does not have, or a raw control character, which has to be written as an
/// escape.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct InvalidEscape {
    /// The piece as the source writes it: an escape from its backslash, or the
    /// raw control character alone.
    pub(crate) escape: String,
}

/// The value of the string literal `token`, the text of a
/// [`SyntaxKind::String`](crate::SyntaxKind::String) token with its quotes:
/// each escape of typl reference §2.6 is replaced by the character it names.
/// A `\uXXXX` high surrogate and the `\uXXXX` low surrogate after it name one
/// character. Any other escape, a surrogate without its pair included, and a
/// raw character U+0000 to U+001F (RFC 8259 §7) is an [`InvalidEscape`].
pub fn string_value(token: &str) -> Result<String, InvalidEscape> {
    let inner = token
        .strip_prefix('"')
        .and_then(|rest| rest.strip_suffix('"'))
        .unwrap_or(token);
    let mut value = String::with_capacity(inner.len());
    let mut rest = inner;
    while let Some(at) = rest.find(|c| c == '\\' || is_raw_control(c)) {
        value.push_str(&rest[..at]);
        if let Some(control) = rest[at..].chars().next().filter(|c| is_raw_control(*c)) {
            return Err(InvalidEscape {
                escape: control.to_string(),
            });
        }
        let (character, length) = escape(&rest[at..])?;
        value.push(character);
        rest = &rest[at + length..];
    }
    value.push_str(rest);
    Ok(value)
}

/// Whether a string literal cannot hold `character` as it is (RFC 8259 §7).
pub(crate) fn is_raw_control(character: char) -> bool {
    character < '\u{20}'
}

/// The character the escape at the start of `text` names, and the number of
/// bytes the escape takes. `text` starts with a backslash.
fn escape(text: &str) -> Result<(char, usize), InvalidEscape> {
    let invalid = |length: usize| InvalidEscape {
        escape: text[..length].to_string(),
    };
    let Some(letter) = text[1..].chars().next() else {
        return Err(invalid(1));
    };
    let character = match letter {
        '"' | '\\' | '/' => letter,
        'b' => '\u{8}',
        'f' => '\u{c}',
        'n' => '\n',
        'r' => '\r',
        't' => '\t',
        'u' => return unicode_escape(text),
        _ => return Err(invalid(1 + letter.len_utf8())),
    };
    Ok((character, 2))
}

/// [`escape`] for a `text` that starts with `\u`: one escape, or a surrogate
/// pair of two.
fn unicode_escape(text: &str) -> Result<(char, usize), InvalidEscape> {
    let hex_digits = text[2..]
        .bytes()
        .take(4)
        .take_while(u8::is_ascii_hexdigit)
        .count();
    let invalid = || InvalidEscape {
        escape: text[..2 + hex_digits].to_string(),
    };
    let unit = code_unit(text).ok_or_else(invalid)?;
    let (code_point, length) = match unit {
        0xD800..=0xDBFF => match text.get(6..).and_then(code_unit) {
            Some(low @ 0xDC00..=0xDFFF) => (0x10000 + ((unit - 0xD800) << 10) + (low - 0xDC00), 12),
            _ => return Err(invalid()),
        },
        _ => (unit, 6),
    };
    // A low surrogate without a high one before it is not a character.
    match char::from_u32(code_point) {
        Some(character) => Ok((character, length)),
        None => Err(invalid()),
    }
}

/// The code unit of the `\uXXXX` escape at the start of `text`, when one is
/// there.
fn code_unit(text: &str) -> Option<u32> {
    let digits = text.strip_prefix("\\u")?.get(..4)?;
    // `from_str_radix` accepts a leading `+`, so the digits are tested first.
    digits
        .bytes()
        .all(|byte| byte.is_ascii_hexdigit())
        .then(|| u32::from_str_radix(digits, 16).ok())
        .flatten()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn each_escape_names_one_character() {
        let cases = [
            (r#""plain é 😀""#, "plain é 😀"),
            (r#""say \"hi\"""#, "say \"hi\""),
            (r#""a\\b\/c""#, "a\\b/c"),
            (r#""\b\f\n\r\t""#, "\u{8}\u{c}\n\r\t"),
            (r#""\u0041\u00e9\u00E9\u0000""#, "Aéé\0"),
            (r#""\uD83D\uDE00""#, "😀"),
            (r#""\uD800\uDC00\uDBFF\uDFFF""#, "\u{10000}\u{10FFFF}"),
            (r#""\\u0041""#, "\\u0041"),
        ];
        for (token, value) in cases {
            assert_eq!(string_value(token).as_deref(), Ok(value), "{token}");
        }
    }

    #[test]
    fn any_other_escape_is_refused() {
        let cases = [
            (r#""\q""#, r"\q"),
            (r#""\é""#, r"\é"),
            (r#""\u12""#, r"\u12"),
            (r#""\uZZZZ""#, r"\u"),
            (r#""\u+041""#, r"\u"),
            (r#""\U0041""#, r"\U"),
            (r#""\uD83D""#, r"\uD83D"),
            (r#""\uD83D\u0041""#, r"\uD83D"),
            (r#""\uD83Dx\uDE00""#, r"\uD83D"),
            (r#""\uDE00""#, r"\uDE00"),
        ];
        for (token, escape) in cases {
            assert_eq!(
                string_value(token),
                Err(InvalidEscape {
                    escape: escape.to_string()
                }),
                "{token}"
            );
        }
    }

    #[test]
    fn a_raw_control_character_is_refused() {
        for control in ['\0', '\u{8}', '\t', '\n', '\r', '\u{1f}'] {
            assert_eq!(
                string_value(&format!("\"a{control}b\"")),
                Err(InvalidEscape {
                    escape: control.to_string()
                }),
                "{control:?}"
            );
        }
    }

    #[test]
    fn a_character_from_u0020_on_is_accepted_raw() {
        for character in [' ', '\u{7f}', '\u{85}', '\u{2028}'] {
            assert_eq!(
                string_value(&format!("\"a{character}b\"")),
                Ok(format!("a{character}b")),
                "{character:?}"
            );
        }
    }

    /// The decoder reads from left to right and reports the first piece it
    /// refuses.
    #[test]
    fn the_first_refused_piece_is_reported() {
        for (token, piece) in [("\"\\q\t\"", r"\q"), ("\"\t\\q\"", "\t")] {
            assert_eq!(
                string_value(token),
                Err(InvalidEscape {
                    escape: piece.to_string()
                }),
                "{token:?}"
            );
        }
    }
}
