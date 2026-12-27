//! The escapes of a string literal (typl reference §2.6) are decoded once, and
//! each emit writes the value with the escapes of its own language.

use ridlc::Emit;

/// Holds a quote, a backslash, a line feed, a tab, a character outside the
/// basic multilingual plane and U+0000.
const SOURCE: &str = r#"package t.p

/// A line.
type Line : string [0..16] = "q\"b\\s\nl\tt\uD83D\uDE00z\u0000"
/// Bytes.
type Raw : bytes [0..16] = "\u0000\"\n"
/// A typed constant.
const NAMED : Line = "q\"b\\s\nl\tt\uD83D\uDE00z\u0000"

/// The interface.
interface I {
  /// The signal.
  signal s : Line = "g\"\\\n\t\uD83D\uDE00\u0000" @100ms
}
"#;

/// The value of the literal of `Line` and `NAMED`.
const VALUE: &str = "q\"b\\s\nl\tt\u{1F600}z\0";

#[test]
fn each_emit_writes_the_value_of_a_string_literal() {
    let work = tempfile::tempdir().expect("a temp dir");
    let src = work.path().join("src");
    let out = work.path().join("out");
    std::fs::create_dir(&src).unwrap();
    std::fs::write(
        src.join("ridl.toml"),
        "[package]\nname = \"t.p\"\nversion = \"1.0.0\"\n",
    )
    .unwrap();
    std::fs::write(src.join("p.ridl"), SOURCE).unwrap();
    let run = ridlc::run_build(
        &src,
        &out,
        &[Emit::Rust, Emit::TypeScript, Emit::IrJson],
        false.into(),
    )
    .expect("the build runs");
    assert!(!run.has_error());
    let read = |name: &str| std::fs::read_to_string(out.join(name)).expect("the file is written");

    let ir: serde_json::Value = serde_json::from_str(&read("t.p.ir.json")).unwrap();
    let decl = |name: &str| {
        ir["decls"]
            .as_array()
            .unwrap()
            .iter()
            .find(|decl| decl["name"] == name)
            .unwrap_or_else(|| panic!("`{name}` is declared"))
            .clone()
    };
    assert_eq!(decl("Line")["typeDef"]["declaredInit"], VALUE);
    assert_eq!(decl("NAMED")["constDef"]["value"], VALUE);
    assert_eq!(decl("Raw")["typeDef"]["declaredInit"], "\0\"\n");
    assert_eq!(
        ir["interfaces"][0]["interactions"][0]["signalDef"]["declaredInit"],
        "g\"\\\n\t\u{1F600}\0"
    );

    let rust = read("t.p.rs");
    let rust_literal = r#""q\"b\\s\nl\tt😀z\0""#;
    assert!(
        rust.contains(&format!(
            "pub const NAMED: &::core::primitive::str = {rust_literal};"
        )),
        "{rust}"
    );
    assert!(
        rust.contains(&format!("String::from({rust_literal})")),
        "{rust}"
    );
    assert!(rust.contains(r#""\0\"\n".as_bytes()"#), "{rust}");

    let typescript = read("t.p.ts");
    let ts_literal = r#"'q"b\\s\nl\tt😀z\u0000'"#;
    assert!(
        typescript.contains(&format!("export const NAMED = {ts_literal} as const;")),
        "{typescript}"
    );
    assert!(
        typescript.contains(&format!("return {ts_literal} as Line;")),
        "{typescript}"
    );
}
