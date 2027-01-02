//! TYPL-117 `old-match-keyword`: the spelling `match` of the pattern constraint
//! keyword, which is `matches` (typl reference §17.7).
//!
//! The parser accepts the old word in a constraint for one release. Three
//! places go when it does: this module, `Parser::accept_old_match` with the old
//! word in `starts_regex` of `ridl-syntax`, and `respell_old_match` of
//! `ridl-fmt`.

use ridl_core::db::InputFile;
use ridl_core::diag::{DiagCode, Diagnostic, FixIt, Severity, Span};
use ridl_syntax::SyntaxKind;
use ridl_syntax::ast::AstNode;

use crate::check::Checker;
use crate::resolve::source_file;

/// Adds one warning for each `match` written as the pattern constraint keyword
/// in the files of the package, with the fix-it that writes `matches`.
pub(crate) fn lint_package(checker: &mut Checker<'_>, files: &[InputFile]) {
    for (index, file) in files.iter().enumerate() {
        let root = source_file(checker.db, *file).syntax().clone();
        let old = root
            .descendants_with_tokens()
            .filter_map(|element| element.into_token())
            .filter(|token| token.kind() == SyntaxKind::MatchesKw && token.text() == "match");
        for token in old {
            let span = Span {
                file: checker.file_ids[index],
                range: token.text_range(),
            };
            checker.diagnostics.push(Diagnostic {
                code: DiagCode::TYPL_117,
                severity: Severity::Warning,
                message: "the pattern constraint keyword is `matches`, not `match`".to_string(),
                primary: span,
                labels: Vec::new(),
                fixits: vec![FixIt {
                    span,
                    replacement: "matches".to_string(),
                    label: "write `matches`".to_string(),
                }],
            });
        }
    }
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeMap;

    use ridl_core::TimingDefaults;
    use ridl_core::db::{InputFile, RidlDatabase};
    use ridl_core::diag::{DiagCode, Severity, SourceMap};
    use ridl_core::package::{Package, PackageOrigin, Workspace};
    use ridl_core::std_lib::std_package;

    use crate::check::{CheckedPackage, check_package};

    fn check(path: &str, text: &str) -> CheckedPackage {
        let mut db = RidlDatabase::default();
        let std = std_package(&mut db);
        // A first file with no constraint, so that a warning placed in the
        // wrong file of the package is seen.
        let first = InputFile::new(&db, "app/0.typl".into(), "package app\n".into());
        let file = InputFile::new(&db, path.to_string(), text.to_string());
        let package = Package::new(
            &db,
            "app".to_string(),
            "app".to_string(),
            vec![first, file],
            PackageOrigin::WorkspaceMember,
            BTreeMap::new(),
            TimingDefaults::default(),
            None,
        );
        let workspace = Workspace::new(&db, vec![package], BTreeMap::new());
        check_package(&db, workspace, package, std)
    }

    /// Each old word draws one warning on the word itself, whose fix-it writes
    /// `matches`; the new word draws none; the IR of both is the same.
    #[test]
    fn match_in_a_constraint_draws_one_warning_for_each_word() {
        for (path, text, clauses) in [
            (
                "app/a.typl",
                "package app\nconst P = /[A-Z]+/\ntype T : string [1..8 matches /a/ matches P]\n",
                2,
            ),
            (
                "app/a.typl",
                "package app\ntype T : string [matches /match matches/]\n",
                1,
            ),
            (
                "app/a.ridl",
                "package app\nstruct S { t : string [8 matches /a/] }\n",
                1,
            ),
            // The clause is an error on `bytes`, and its keyword is old too.
            (
                "app/a.typl",
                "package app\ntype T : bytes [4 matches /a/]\n",
                1,
            ),
        ] {
            let new = check(path, text);
            assert!(
                new.diagnostics.iter().all(|d| d.code != DiagCode::TYPL_117),
                "{:?}",
                new.diagnostics
            );
            let old_text = text
                .replace("matches /", "match /")
                .replace("matches P", "match P");
            let old = check(path, &old_text);
            let warnings: Vec<_> = old
                .diagnostics
                .iter()
                .filter(|d| d.code == DiagCode::TYPL_117)
                .collect();
            assert_eq!(warnings.len(), clauses, "{old_text}");
            assert_eq!(
                old.diagnostics.len(),
                new.diagnostics.len() + clauses,
                "no other diagnostic: {:?}",
                old.diagnostics
            );
            let mut sources = SourceMap::new();
            sources.file_id("app/0.typl", "package app\n");
            let second = sources.file_id(path, &old_text);
            let mut fixed = old_text.clone();
            for warning in warnings.iter().rev() {
                assert_eq!(warning.severity, Severity::Warning);
                assert_eq!(warning.primary.file, second, "the second file");
                assert_eq!(
                    warning.message,
                    "the pattern constraint keyword is `matches`, not `match`"
                );
                let range = std::ops::Range::<usize>::from(warning.primary.range);
                assert_eq!(&old_text[range.clone()], "match", "{old_text}");
                let [fixit] = warning.fixits.as_slice() else {
                    panic!("one fix-it: {warning:?}");
                };
                assert_eq!(fixit.span, warning.primary);
                fixed.replace_range(range, &fixit.replacement);
            }
            assert_eq!(fixed, text, "the fix-its restore the new spelling");
            assert_eq!(old.ir, new.ir, "{old_text}");
        }
    }
}
