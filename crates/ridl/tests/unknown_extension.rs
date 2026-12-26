//! A file that the command line names, and whose extension is not `.typl`,
//! `.ridl` or `.rsdl`, is refused with exit 2 by every `ridl` subcommand that
//! reads source files, and `ridl fmt` leaves its bytes unchanged
//! (driftsys/ridl#1577). A directory walk ignores such a file.

use std::path::Path;
use std::process::Command;

use tempfile::TempDir;

/// Parses as typl, and `ridl fmt` would rewrite it.
const SPEED: &str = "package demo\ntype    Speed:   km/h [0..250]\n";

const MANIFEST: (&str, &str) = (
    "ridl.toml",
    "[package]\nname = \"demo\"\nversion = \"1.0.0\"\n",
);

fn tree(files: &[(&str, &str)]) -> TempDir {
    let dir = tempfile::tempdir().expect("create the fixture");
    for (path, text) in files {
        let path = dir.path().join(path);
        std::fs::create_dir_all(path.parent().expect("a file has a parent"))
            .expect("create the fixture directory");
        std::fs::write(&path, text).expect("write the fixture file");
    }
    dir
}

/// Runs `ridl` in `dir` and returns `(exit_code, stdout and stderr)`.
fn ridl(dir: &Path, args: &[&str]) -> (i32, String) {
    let output = Command::new(env!("CARGO_BIN_EXE_ridl"))
        .args(args)
        .current_dir(dir)
        .output()
        .expect("the ridl binary must run");
    let mut text = String::from_utf8_lossy(&output.stdout).into_owned();
    text.push_str(&String::from_utf8_lossy(&output.stderr));
    (output.status.code().expect("an exit code"), text)
}

const EXTENSIONS: &str = "the source file extensions are `.typl`, `.ridl` and `.rsdl`";

/// Every subcommand that reads source files, over `file`.
fn commands(file: &str) -> Vec<Vec<&str>> {
    vec![
        vec!["check", file],
        vec!["check", file, "--format", "json"],
        vec!["build", file, "--out-dir", "out"],
        vec!["test", file],
        vec!["baseline", file],
        vec!["lock", file],
        vec!["fmt", file],
        vec!["fmt", file, "--check"],
        vec!["diff", file, file],
    ]
}

fn assert_refused(dir: &Path, args: &[&str], file: &str, cause: &str) {
    let before = std::fs::read(dir.join(file)).expect("read the named file");
    let (code, text) = ridl(dir, args);
    assert_eq!(code, 2, "{args:?}: {text}");
    assert!(
        text.contains(&format!("`{file}` is not a source file: {cause}")),
        "{args:?}: {text}"
    );
    assert!(text.contains(EXTENSIONS), "{args:?}: {text}");
    assert_eq!(
        std::fs::read(dir.join(file)).expect("read the named file"),
        before,
        "{args:?} must not write the file"
    );
    for written in ["out", ".ridl", "interfaces.lock"] {
        assert!(!dir.join(written).exists(), "{args:?} wrote {written}");
    }
}

#[test]
fn a_bare_file_with_an_unknown_extension_is_refused() {
    let dir = tree(&[("x.rdl", SPEED)]);
    for args in commands("x.rdl") {
        assert_refused(dir.path(), &args, "x.rdl", "`.rdl` is not a RIDL extension");
    }
}

#[test]
fn a_bare_file_with_no_extension_is_refused() {
    let dir = tree(&[("noext", SPEED)]);
    for args in commands("noext") {
        assert_refused(dir.path(), &args, "noext", "it has no extension");
    }
}

#[test]
fn a_file_with_an_unknown_extension_inside_a_package_is_refused() {
    let dir = tree(&[MANIFEST, ("a.typl", SPEED), ("x.rdl", SPEED)]);
    for args in commands("x.rdl") {
        assert_refused(dir.path(), &args, "x.rdl", "`.rdl` is not a RIDL extension");
    }
}

#[test]
fn fmt_does_not_rewrite_an_rmdl_or_rxdl_file() {
    for extension in ["rmdl", "rxdl"] {
        let file = format!("x.{extension}");
        let dir = tree(&[(&file, SPEED)]);
        let (code, text) = ridl(dir.path(), &["fmt", &file]);
        assert_eq!(code, 2, "{text}");
        assert!(
            text.contains(&format!(
                "`.{extension}` is not a supported source file extension"
            )),
            "{text}"
        );
        assert!(text.contains(EXTENSIONS), "{text}");
        assert_eq!(
            std::fs::read_to_string(dir.path().join(&file)).unwrap(),
            SPEED
        );
    }
}

#[test]
fn check_of_a_bare_rxdl_file_keeps_its_message() {
    let dir = tree(&[("x.rxdl", SPEED)]);
    let (code, text) = ridl(dir.path(), &["check", "x.rxdl"]);
    assert_eq!(code, 2, "{text}");
    assert!(
        text.contains("`x.rxdl` is not compiled: `.rxdl` is not a supported source file extension"),
        "{text}"
    );
}

#[test]
fn check_of_an_rmdl_file_in_a_package_keeps_ridl_417() {
    let dir = tree(&[MANIFEST, ("x.rmdl", SPEED)]);
    let (code, text) = ridl(dir.path(), &["check", "x.rmdl"]);
    assert_eq!(code, 0, "{text}");
    assert!(text.contains("RIDL-417"), "{text}");
}

#[test]
fn a_directory_walk_still_reports_an_rmdl_file_with_ridl_417() {
    let dir = tree(&[MANIFEST, ("x.rmdl", SPEED)]);
    let (code, text) = ridl(dir.path(), &["check", "."]);
    assert_eq!(code, 0, "{text}");
    assert!(text.contains("RIDL-417"), "{text}");
}

#[test]
fn a_directory_walk_ignores_a_file_with_an_unknown_extension() {
    let dir = tree(&[MANIFEST, ("demo.rdl", SPEED)]);
    for args in [["check", "."], ["fmt", "."]] {
        let (code, text) = ridl(dir.path(), &args);
        assert_eq!((code, text.as_str()), (0, ""), "{args:?}");
    }
    assert_eq!(
        std::fs::read_to_string(dir.path().join("demo.rdl")).unwrap(),
        SPEED
    );
}

#[test]
fn a_directory_whose_name_has_an_unknown_extension_is_loaded() {
    let dir = tree(&[("p.rdl/ridl.toml", MANIFEST.1), ("p.rdl/a.typl", SPEED)]);
    let (code, text) = ridl(dir.path(), &["check", "p.rdl"]);
    assert_eq!(code, 0, "{text}");
}

#[test]
fn the_manifest_path_still_designates_its_workspace() {
    let dir = tree(&[MANIFEST, ("a.typl", SPEED)]);
    for args in [
        vec!["check", "ridl.toml"],
        vec!["diff", "ridl.toml", "ridl.toml"],
    ] {
        let (code, text) = ridl(dir.path(), &args);
        assert_eq!(code, 0, "{args:?}: {text}");
    }
}

/// An upper-case extension is not refused: the file is read as typl, as
/// before.
#[test]
fn an_upper_case_extension_is_read_as_before() {
    let dir = tree(&[("x.TYPL", SPEED)]);
    let (code, text) = ridl(dir.path(), &["check", "x.TYPL"]);
    assert_eq!(code, 0, "{text}");
    let (code, text) = ridl(dir.path(), &["fmt", "x.TYPL"]);
    assert_eq!(code, 0, "{text}");
    assert_ne!(
        std::fs::read_to_string(dir.path().join("x.TYPL")).unwrap(),
        SPEED
    );
}

#[test]
fn a_missing_file_with_an_unknown_extension_is_reported_as_missing() {
    let dir = tree(&[]);
    let (code, text) = ridl(dir.path(), &["check", "x.rdl"]);
    assert_eq!(
        (code, text.as_str()),
        (2, "error: `x.rdl` does not exist\n")
    );
}

#[test]
fn vendor_refuses_a_file_with_an_unknown_extension() {
    let dir = tree(&[MANIFEST, ("a.typl", SPEED), ("x.rdl", SPEED)]);
    for args in [vec!["vendor", "x.rdl"], vec!["vendor", "x.rdl", "--check"]] {
        assert_refused(dir.path(), &args, "x.rdl", "`.rdl` is not a RIDL extension");
    }
}

/// The manifest is recognised by its name in any letter case, for a file
/// system that ignores case. Both files are written, so that the path exists
/// on a case-sensitive file system too.
#[test]
fn the_manifest_path_is_recognised_in_any_letter_case() {
    let dir = tree(&[MANIFEST, ("Ridl.toml", MANIFEST.1), ("a.typl", SPEED)]);
    let (code, text) = ridl(dir.path(), &["check", "Ridl.toml"]);
    assert_eq!(code, 0, "{text}");
}

/// Only the exact file name is the manifest: a longer name that starts or
/// ends with `ridl.toml` is refused as any other file.
#[test]
fn a_name_that_only_contains_the_manifest_name_is_refused() {
    let dir = tree(&[
        MANIFEST,
        ("a.typl", SPEED),
        ("xridl.toml", MANIFEST.1),
        ("ridl.toml.bak", MANIFEST.1),
    ]);
    for name in ["xridl.toml", "ridl.toml.bak"] {
        let (code, text) = ridl(dir.path(), &["check", name]);
        assert_eq!(code, 2, "{name}: {text}");
        assert!(text.contains(name), "{name}: {text}");
    }
}

/// Inside a package the walk ignores a file with an upper-case extension, so
/// `check` does not read the named file. `fmt` reads it.
#[test]
fn an_upper_case_extension_in_a_package_is_not_loaded() {
    let dir = tree(&[
        MANIFEST,
        ("a.typl", SPEED),
        ("x.RIDL", "this is garbage (\n"),
    ]);
    let (code, text) = ridl(dir.path(), &["check", "x.RIDL"]);
    assert_eq!(code, 0, "{text}");
    assert!(!text.contains("x.RIDL"), "{text}");
    let (code, text) = ridl(dir.path(), &["fmt", "x.RIDL"]);
    assert_eq!(code, 1, "{text}");
    assert!(text.contains("x.RIDL"), "{text}");
}
