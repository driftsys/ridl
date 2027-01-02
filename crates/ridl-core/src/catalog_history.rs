//! The `<unit>.catalogs` file: the catalog hashes of a unit's published
//! baselines, newest first, back to the last history restart. And the
//! `<unit>.interfaces` file: the same history for each interface of the unit.
//!
//! Each file is UTF-8. It may start with one byte order mark (U+FEFF), which
//! carries no meaning. A mark anywhere else, outside a comment line, makes
//! the file malformed. The writer emits no mark.

use std::collections::BTreeMap;
use std::fmt;

/// The file name suffix, appended to the unit's name.
pub const FILE_SUFFIX: &str = ".catalogs";

/// The first line of a rendered file.
pub const HEADER: &str = "# catalogs of this unit's published baselines, newest first";

/// Marks hashes judged under the current history rules (ADR-0014 decision 15).
/// A snapshot without clause trees needs no marker of its own: the snapshot
/// itself shows that the trees are absent.
pub const RULE_MARKER: &str = "# history rules: 1";

/// The hashes of a history file, newest first, with no duplicate.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct CatalogHistory {
    /// Catalog hashes, newest first.
    pub hashes: Vec<[u8; 32]>,
}

/// A line of a history file that could not be read.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HistoryError {
    /// The 1-based line number.
    pub line: usize,
    /// What is wrong with the line.
    pub message: String,
}

impl fmt::Display for HistoryError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "line {}: {}", self.line, self.message)
    }
}

impl std::error::Error for HistoryError {}

/// Reads a history file. Lines end with `\n`, and one `\r` before it is
/// dropped, so a file checked out with CRLF line endings reads the same. An
/// empty line and a line that starts with `#` are skipped; every other line
/// is exactly 64 lowercase hex characters, with no space or other padding,
/// and no hash repeats. Use [`parse_with_marker`] when deciding which hashes
/// are safe to carry into a compatible catalog list.
pub fn parse(text: &str) -> Result<CatalogHistory, HistoryError> {
    parse_with_marker(text).map(|(history, _)| history)
}

/// Reads the hashes and reports whether the current rule marker is present.
/// A history without the marker can contribute only its first hash.
pub fn parse_with_marker(text: &str) -> Result<(CatalogHistory, bool), HistoryError> {
    let text = ridl_ir::strip_byte_order_mark(text);
    let mut hashes: Vec<[u8; 32]> = Vec::new();
    let mut marked = false;
    for (index, raw) in text.split_terminator('\n').enumerate() {
        let line = index + 1;
        let raw = raw.strip_suffix('\r').unwrap_or(raw);
        marked |= raw == RULE_MARKER;
        if raw.is_empty() || raw.starts_with('#') {
            continue;
        }
        let hash = decode_hash(raw).ok_or_else(|| HistoryError {
            line,
            message: "expected 64 lowercase hex characters".to_string(),
        })?;
        if hashes.contains(&hash) {
            return Err(HistoryError {
                line,
                message: "the hash is listed twice".to_string(),
            });
        }
        hashes.push(hash);
    }
    Ok((CatalogHistory { hashes }, marked))
}

fn decode_hash(text: &str) -> Option<[u8; 32]> {
    let bytes = text.as_bytes();
    if bytes.len() != 64 {
        return None;
    }
    let digit = |c: u8| match c {
        b'0'..=b'9' => Some(c - b'0'),
        b'a'..=b'f' => Some(c - b'a' + 10),
        _ => None,
    };
    let mut out = [0u8; 32];
    for (slot, pair) in out.iter_mut().zip(bytes.chunks(2)) {
        *slot = digit(pair[0])? << 4 | digit(pair[1])?;
    }
    Some(out)
}

impl CatalogHistory {
    /// Writes the header and the rule marker, then one lowercase hex line per
    /// hash. The marker states that the current rules judged every hash, so the
    /// caller first drops the hashes that an unmarked file cannot contribute.
    pub fn render(&self) -> String {
        let mut out = format!("{HEADER}\n{RULE_MARKER}\n");
        for hash in &self.hashes {
            for byte in hash {
                out.push_str(&format!("{byte:02x}"));
            }
            out.push('\n');
        }
        out
    }

    /// Inserts `hash` at the front and removes any later copy of it.
    pub fn push_front(&mut self, hash: [u8; 32]) {
        self.hashes.retain(|existing| *existing != hash);
        self.hashes.insert(0, hash);
    }
}

/// The file name suffix of the interface histories, appended to the unit's name.
pub const INTERFACE_FILE_SUFFIX: &str = ".interfaces";

/// The first line of a rendered `<unit>.interfaces` file.
pub const INTERFACE_HEADER: &str =
    "# interface hashes of this unit's published baselines, by number, newest first";

/// The history of each interface of a unit, by interface number.
pub type InterfaceHistories = BTreeMap<u32, CatalogHistory>;

/// Reads a `<unit>.interfaces` file with the line rules of [`parse`], except
/// that an entry is an interface number, one space and a hash. The number has
/// no sign and no leading zero, and is not 0. The entries of one number are
/// together, the numbers ascend, and no hash repeats within one number.
///
/// Returns the histories and how many hashes were dropped: a file without the
/// current rule marker contributes only the first hash of each number. Every
/// line is checked first, the dropped ones included.
pub fn parse_interfaces(text: &str) -> Result<(InterfaceHistories, usize), HistoryError> {
    let text = ridl_ir::strip_byte_order_mark(text);
    let mut histories = InterfaceHistories::new();
    let mut marked = false;
    for (index, raw) in text.split_terminator('\n').enumerate() {
        let raw = raw.strip_suffix('\r').unwrap_or(raw);
        marked |= raw == RULE_MARKER;
        if raw.is_empty() || raw.starts_with('#') {
            continue;
        }
        let malformed = |message: &str| HistoryError {
            line: index + 1,
            message: message.to_string(),
        };
        let (number, hash) = raw
            .split_once(' ')
            .ok_or_else(|| malformed("expected an interface number, a space and a hash"))?;
        let number = decode_number(number)
            .ok_or_else(|| malformed("expected an interface number from 1, in plain decimal"))?;
        let hash =
            decode_hash(hash).ok_or_else(|| malformed("expected 64 lowercase hex characters"))?;
        if histories
            .last_key_value()
            .is_some_and(|(last, _)| *last > number)
        {
            return Err(malformed(
                "the interface numbers are not in ascending order",
            ));
        }
        let history = histories.entry(number).or_default();
        if history.hashes.contains(&hash) {
            return Err(malformed("the hash is listed twice for this interface"));
        }
        history.hashes.push(hash);
    }
    let mut dropped = 0;
    if !marked {
        for history in histories.values_mut() {
            dropped += history.hashes.len() - 1;
            history.hashes.truncate(1);
        }
    }
    Ok((histories, dropped))
}

/// An interface number exactly as [`render_interfaces`] writes it.
fn decode_number(text: &str) -> Option<u32> {
    let number: u32 = text.parse().ok()?;
    (number != 0 && number.to_string() == text).then_some(number)
}

/// Writes the header and the rule marker, then one line per hash, grouped by
/// number in ascending order. As for [`CatalogHistory::render`], the marker
/// states that the current rules judged every hash.
pub fn render_interfaces(histories: &InterfaceHistories) -> String {
    let mut out = format!("{INTERFACE_HEADER}\n{RULE_MARKER}\n");
    for (number, history) in histories {
        for hash in &history.hashes {
            out.push_str(&format!("{number} "));
            for byte in hash {
                out.push_str(&format!("{byte:02x}"));
            }
            out.push('\n');
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_leading_byte_order_mark_is_accepted() {
        let hash = "ab".repeat(32);
        let expected = format!("{HEADER}\n{RULE_MARKER}\n{hash}\n");
        for body in [expected.clone(), expected.replace('\n', "\r\n"), hash] {
            let history = parse(&format!("\u{feff}{body}"));
            assert_eq!(
                history.map(|history| history.render()),
                Ok(expected.clone())
            );
        }
    }

    #[test]
    fn a_byte_order_mark_elsewhere_is_malformed_except_in_a_comment() {
        let hash = "ab".repeat(32);
        assert_eq!(
            parse(&format!("#\u{feff}\n{hash}")).unwrap().hashes,
            [[0xab; 32]]
        );
        for (prefix, line) in [
            ("\u{feff}\u{feff}", 1),
            ("# header\n\u{feff}", 2),
            ("\u{feff}# header\n\u{feff}", 2),
        ] {
            assert_eq!(parse(&format!("{prefix}{hash}")).unwrap_err().line, line);
        }
    }

    #[test]
    fn a_rendered_history_parses_back_in_order() {
        let history = CatalogHistory {
            hashes: vec![[1; 32], [2; 32]],
        };
        let text = history.render();
        let (parsed, marked) = parse_with_marker(&text).unwrap();
        assert!(marked);
        assert_eq!(parsed.hashes, vec![[1; 32], [2; 32]]);
        let (legacy, marked) =
            parse_with_marker(&text.replace(RULE_MARKER, "# old rules")).unwrap();
        assert!(!marked);
        assert_eq!(legacy, parsed);
    }

    /// The marker is the whole line, on any line and with either line ending.
    /// Another rule version is not the current one.
    #[test]
    fn only_the_exact_marker_line_marks_a_history() {
        let hash = "ab".repeat(32);
        let marked = |text: &str| parse_with_marker(text).unwrap().1;
        assert!(marked(&format!("{RULE_MARKER}\n{hash}\n")));
        assert!(marked(&format!(
            "# a\r\n# b\r\n{RULE_MARKER}\r\n{hash}\r\n"
        )));
        assert!(marked(&format!("{hash}\n{RULE_MARKER}\n")));
        for other in ["0", "2", "10", "1 ", ""] {
            assert!(
                !marked(&format!("# history rules: {other}\n{hash}\n")),
                "{other}"
            );
        }
    }

    #[test]
    fn render_writes_the_header_and_rule_marker_then_lowercase_hex() {
        let text = CatalogHistory {
            hashes: vec![[0xab; 32]],
        }
        .render();
        assert_eq!(
            text,
            format!("{HEADER}\n# history rules: 1\n{}\n", "ab".repeat(32))
        );
    }

    #[test]
    fn blank_and_comment_lines_are_skipped() {
        let text = format!("{HEADER}\n\n# note\n{}\n", "00".repeat(32));
        assert_eq!(parse(&text).unwrap().hashes, vec![[0; 32]]);
    }

    #[test]
    fn a_line_that_is_not_64_hex_characters_is_refused_with_its_line_number() {
        let text = format!("{HEADER}\n{}\nnot-a-hash\n", "00".repeat(32));
        let err = parse(&text).unwrap_err();
        assert_eq!(err.line, 3);
    }

    #[test]
    fn a_line_longer_than_64_characters_is_refused() {
        assert!(parse(&format!("{}00\n", "00".repeat(32))).is_err());
    }

    #[test]
    fn hex_decodes_to_the_exact_bytes() {
        const HEX: &str = "00a302a904af06b508bb0ac10cc70ecd10d312d914df16e518eb1af11cf71efd";
        const BYTES: [u8; 32] = [
            0x00, 0xa3, 0x02, 0xa9, 0x04, 0xaf, 0x06, 0xb5, 0x08, 0xbb, 0x0a, 0xc1, 0x0c, 0xc7,
            0x0e, 0xcd, 0x10, 0xd3, 0x12, 0xd9, 0x14, 0xdf, 0x16, 0xe5, 0x18, 0xeb, 0x1a, 0xf1,
            0x1c, 0xf7, 0x1e, 0xfd,
        ];
        let parsed = parse(&format!("{HEX}\n")).unwrap();
        assert_eq!(parsed.hashes, vec![BYTES]);
        assert_eq!(parsed.render(), format!("{HEADER}\n{RULE_MARKER}\n{HEX}\n"));
    }

    #[test]
    fn surrounding_whitespace_is_refused() {
        let line = "00".repeat(32);
        assert!(parse(&format!(" {line}\n")).is_err());
        assert!(parse(&format!("{line} \n")).is_err());
        assert!(parse(&format!("{line} \r\n")).is_err());
    }

    #[test]
    fn crlf_line_endings_are_read_as_lf() {
        let text = format!(
            "{HEADER}\r\n\r\n{}\r\n{}\r\n",
            "00".repeat(32),
            "11".repeat(32)
        );
        assert_eq!(
            parse(&text),
            Ok(CatalogHistory {
                hashes: vec![[0; 32], [0x11; 32]]
            })
        );
    }

    #[test]
    fn a_second_carriage_return_is_refused() {
        let parsed = parse(&format!("{}\r\r\n", "00".repeat(32)));
        assert!(
            matches!(parsed, Err(HistoryError { line: 1, .. })),
            "{parsed:?}"
        );
    }

    #[test]
    fn uppercase_hex_is_refused() {
        assert!(parse(&format!("{HEADER}\n{}\n", "AB".repeat(32))).is_err());
    }

    #[test]
    fn a_repeated_hash_is_refused() {
        let line = "00".repeat(32);
        assert!(parse(&format!("{HEADER}\n{line}\n{line}\n")).is_err());
    }

    #[test]
    fn push_front_moves_an_existing_hash_to_the_front() {
        let mut history = CatalogHistory {
            hashes: vec![[1; 32], [2; 32]],
        };
        history.push_front([2; 32]);
        assert_eq!(history.hashes, vec![[2; 32], [1; 32]]);
    }

    fn histories(entries: &[(u32, &[u8])]) -> InterfaceHistories {
        let history = |bytes: &[u8]| CatalogHistory {
            hashes: bytes.iter().map(|byte| [*byte; 32]).collect(),
        };
        entries
            .iter()
            .map(|(number, bytes)| (*number, history(bytes)))
            .collect()
    }

    #[test]
    fn rendered_interface_histories_parse_back() {
        let expected = histories(&[(2, &[0xab, 0x01]), (10, &[0xab])]);
        let text = render_interfaces(&expected);
        let (ab, one) = ("ab".repeat(32), "01".repeat(32));
        assert_eq!(
            text,
            format!("{INTERFACE_HEADER}\n{RULE_MARKER}\n2 {ab}\n2 {one}\n10 {ab}\n")
        );
        assert_eq!(parse_interfaces(&text), Ok((expected.clone(), 0)));
        let windows = format!("\u{feff}{}", text.replace('\n', "\r\n"));
        assert_eq!(parse_interfaces(&windows), Ok((expected.clone(), 0)));
        let blank_lines = text.replace('\n', "\n\n");
        assert_eq!(parse_interfaces(&blank_lines), Ok((expected, 0)));
    }

    #[test]
    fn unmarked_interface_histories_contribute_the_newest_hash_of_each_number() {
        let text = render_interfaces(&histories(&[(1, &[1, 2, 3]), (4, &[5, 6])]));
        assert_eq!(
            parse_interfaces(&text.replace(RULE_MARKER, "# history rules: 2")),
            Ok((histories(&[(1, &[1]), (4, &[5])]), 3))
        );
    }

    #[test]
    fn a_malformed_interface_entry_is_refused_with_its_line_number() {
        let hash = "ab".repeat(32);
        for bad in [
            hash.clone(),
            format!("0 {hash}"),
            format!("03 {hash}"),
            format!("+3 {hash}"),
            format!("-3 {hash}"),
            format!("4294967296 {hash}"),
            format!("3  {hash}"),
            format!("3\t{hash}"),
            format!(" 3 {hash}"),
            format!("3 {hash} "),
            format!("3 {}", hash.to_uppercase()),
            format!("\u{feff}3 {hash}"),
            "3 ".to_string(),
            // A repeated hash, and a number lower than the one before it.
            format!("2 {hash}"),
            format!("1 {hash}"),
        ] {
            let text = format!("# header\n2 {hash}\n{bad}\n");
            let error = parse_interfaces(&text).expect_err(&bad);
            assert_eq!(error.line, 3, "{bad:?}");
        }
    }
}
