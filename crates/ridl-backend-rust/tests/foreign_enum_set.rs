//! The codecs of one package build the empty value of an enum set that another
//! package declares (typl §3.2 and §9). The tuple constructor of the generated
//! type is private to the module of the declaring package, so the codec of the
//! other package has to use a public item.
//!
//! The workspace goes through `ridlc::run_build`, as `ridl build` does, and the
//! generated crate is compiled with plain `rustc` and then run.

#[path = "support/rustc.rs"]
mod rustc;

use std::path::Path;
use std::process::Command;

const DECLARING: &str = "package x.a
enum Mode { OFF = 0  ON = 1 }
enumset Modes : Mode
enumset Bits { A = 0  B = 40 }
open enumset Lamps { LOW = 0  HIGH = 1 }
struct Local { twin : [Modes; 2] }
";

/// The package `x.b`, which uses the enum sets of `x.a`: struct fields (plain,
/// optional, fixed-length array, variable-length array, map value, tuple,
/// deprecated), union arms, signal, event and fixed payloads, command and query
/// parameters, query results (plain, tuple, fallible), both stream directions,
/// and an inline service.
const USING: &str = "package x.b
struct Panel {
  modes : x.a.Modes
  bits : x.a.Bits
  lamps : x.a.Lamps
  optional : x.a.Modes?
  twin : [x.a.Modes; 2]
  list : [x.a.Bits; 0..3]
  byName : [string [1..8] : x.a.Lamps; 0..3]
  pair : (modes : x.a.Modes, lamps : x.a.Lamps)
  /// @deprecated \"read `modes`\"
  old : x.a.Modes
}
error enum Failure { BUSY = 0 }
union Pick {
  modes : x.a.Modes
  bits : x.a.Bits
  lamps : x.a.Lamps
}
interface Station {
  event panel : Panel @[50ms..500ms]
  event pick : Pick @[50ms..500ms]
  signal modes : x.a.Modes @[50ms..500ms]
  command set(bits : x.a.Bits, lamps : x.a.Lamps) @[..50ms]
  query read(modes : x.a.Modes) : x.a.Lamps @[..50ms]
  fixed flags : x.a.Modes
  query both() : (modes : x.a.Modes, bits : x.a.Bits) @[..50ms]
  query tryRead(lamps : x.a.Lamps) : Panel | Failure @[..50ms]
  query history(bits : x.a.Bits) : <x.a.Modes> @[..1s]
  command load(data : <x.a.Lamps>) @[..1s]
}
service Wheels {
  signal ticks : x.a.Modes @[50ms..500ms]
  event slipped : x.a.Bits @[50ms..500ms]
}
";

/// Encodes values with every enum set empty and not empty, under each of the
/// three encodings, and reads them back. An empty set is the value that proto3
/// leaves out of the bytes, so its read builds the value from nothing.
const PROGRAM: &str = r#"
#![allow(deprecated)]
use generated::x::{a, b};
use ridl_rt::encoding::{FlatBuffers, Podbuf, Proto3};
use ridl_rt::payload::{Payload, Ref};

macro_rules! round_trip {
    ($ty:ty, $value:expr) => {{
        round_trip!($ty, $value, FlatBuffers);
        round_trip!($ty, $value, Proto3);
        round_trip!($ty, $value, Podbuf);
    }};
    ($ty:ty, $value:expr, $encoding:ty) => {{
        let value: $ty = $value;
        let mut out = vec![0; <$ty as Payload<$encoding>>::MAX_SIZE];
        let bytes = <$ty as Payload<$encoding>>::encode(&value, &mut out).unwrap().bytes;
        let back = Ref::<'_, $ty, $encoding>::verify(bytes).unwrap().decode();
        assert_eq!(back, value, "{}", stringify!($encoding));
    }};
}

fn panel(modes: a::Modes, bits: a::Bits, lamps: a::Lamps) -> b::Panel {
    b::Panel {
        modes,
        bits,
        lamps,
        optional: Some(modes),
        twin: [modes, a::Modes::default()],
        list: vec![bits, a::Bits::default()],
        by_name: vec![("x".into(), lamps)],
        pair: b::PanelPair { modes, lamps },
        old: a::Modes::default(),
    }
}

fn main() {
    round_trip!(
        b::Panel,
        panel(a::Modes::default(), a::Bits::default(), a::Lamps::default())
    );
    round_trip!(b::Panel, panel(a::Modes::ON, a::Bits::B, a::Lamps::HIGH));
    round_trip!(b::Pick, b::Pick::Modes(a::Modes::default()));
    round_trip!(b::Pick, b::Pick::Bits(a::Bits::B));
    round_trip!(b::Pick, b::Pick::Lamps(a::Lamps::default()));
}
"#;

fn write(path: &Path, text: &str) {
    std::fs::write(path, text).expect("the fixture is written");
}

#[test]
fn an_enum_set_of_another_package_compiles_and_round_trips() {
    let dir = tempfile::tempdir().expect("a temp dir is created");
    let root = dir.path();
    write(
        &root.join("ridl.toml"),
        "[workspace]\nmembers = [\"a\", \"b\"]\n\
         [backend.rust]\nencodings = [\"flatbuffers\", \"proto3\", \"podbuf\"]\n",
    );
    for (member, source) in [("a", DECLARING), ("b", USING)] {
        std::fs::create_dir(root.join(member)).expect("the member directory is created");
        write(
            &root.join(member).join("ridl.toml"),
            &format!("[package]\nname = \"x.{member}\"\nversion = \"1.0.0\"\n"),
        );
        write(&root.join(member).join(format!("{member}.ridl")), source);
    }

    let out = root.join("generated");
    let run = ridlc::run_build(root, &out, &[ridlc::Emit::Rust], ridl_core::Frozen::No)
        .expect("the build runs");
    assert!(!run.has_error(), "{:?}", run.diagnostics);

    // `clippy` refuses two forms that this `rustc` build accepts, so they are
    // checked in the text: `unwrap_or` over a `default` call
    // (`clippy::unwrap_or_default`), and a closure around a bare `default`
    // call (`clippy::redundant_closure`). Whitespace is removed because the
    // layout of the generated file may break a call over lines.
    let compact = |file: &str| -> String {
        let text = std::fs::read_to_string(out.join(file)).expect("the module is read");
        text.split_whitespace().collect()
    };
    let using = compact("x.b.rs");
    assert!(
        !using.contains("unwrap_or(<crate::x::a::"),
        "an `unwrap_or` over a `default` call draws a clippy warning"
    );
    assert!(using.contains(".unwrap_or_default()"));
    assert!(
        !using.contains("unwrap_or_else(||<"),
        "a closure that only calls `default` draws a clippy warning"
    );
    // The code of the declaring package keeps the constructor.
    assert!(
        compact("x.a.rs").contains("__it.next().unwrap_or(Modes(0i64))"),
        "a set of the same package is filled through its constructor"
    );

    let ridl_rt = rustc::ridl_rt_rlib(root);
    let library = root.join("libgenerated.rlib");
    let status = Command::new("rustc")
        .args(["--edition", "2021", "--crate-type", "rlib"])
        .args(["--crate-name", "generated", "-D", "warnings"])
        .args(["--cfg", r#"feature="std""#])
        .arg("--extern")
        .arg(format!("ridl_rt={}", ridl_rt.display()))
        .arg(out.join("lib.rs"))
        .arg("-o")
        .arg(&library)
        .status()
        .expect("rustc runs");
    assert!(status.success(), "the generated crate must compile");

    let program = root.join("program.rs");
    write(&program, PROGRAM);
    let binary = root.join("program");
    let status = Command::new("rustc")
        .args(["--edition", "2024", "-D", "warnings"])
        .arg("-L")
        .arg(format!("dependency={}", root.display()))
        .arg("--extern")
        .arg(format!("ridl_rt={}", ridl_rt.display()))
        .arg("--extern")
        .arg(format!("generated={}", library.display()))
        .arg(&program)
        .arg("-o")
        .arg(&binary)
        .status()
        .expect("rustc runs");
    assert!(status.success(), "the program must compile");

    let run = Command::new(&binary).output().expect("the program runs");
    assert!(
        run.status.success(),
        "a value must read back as it was written: {}",
        String::from_utf8_lossy(&run.stderr)
    );
}
