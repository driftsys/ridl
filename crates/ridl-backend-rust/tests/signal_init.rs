//! The `init()` of a generated signal descriptor (ridl §4.4): it is the
//! `= value` written on the signal where one is written, whether or not the
//! payload type has a `Default` impl, and the init value of the payload type
//! otherwise.
//!
//! The workspace goes through `ridlc::run_build`, as `ridl build` does, and the
//! generated crate is compiled with plain `rustc` and then run. This is done
//! once for each wire encoding and once for all three together.

#[path = "support/rustc.rs"]
mod rustc;

use std::path::Path;
use std::process::Command;

/// The package `x.a`: the payload types, and signals of its own types.
const DECLARING: &str = "package x.a
type Level : integer [0..100]
type LevelI : integer [0..100] = 2
type Signed : integer [-9..9]
type Free : integer
type Ratio : float [0.0..1.0 step 0.25]
type RatioI : float [0.0..1.0 step 0.25] = 0.5
type Speed : km/h [0.0..250.0]
type SpeedI : km/h [0.0..250.0] = 3.0
type On : boolean
type OnI : boolean = true
type Name : string [0..8]
type NameI : string [0..8] = \"xy\"
type Short : string [2..4]
type ShortI : string [2..4] = \"xy\"
type Code : string [2..4 matches /[a-z]+/]
type Blob : bytes [0..8]
type BlobI : bytes [0..8] = \"xy\"
type ShortBlob : bytes [2..4]
enum Mode { OFF = 0  ON = 1  AUTO = 2 }
enum Gear {
  NEUTRAL = 0
  /// @deprecated \"select `NEUTRAL`\"
  REVERSE = 1
}
open enum Lamp { OFF = 0  ON = 1 }
const LIMIT : integer = 42
const GREETING : string = \"yo\"
struct Carry {
  kept : LevelI
  /// @deprecated \"read `kept`\"
  old : LevelI
}
interface Own {
  signal level : Level = 7 @[50ms..500ms]
  signal levelI : LevelI = 7 @[50ms..500ms]
  signal signed : Signed = -3 @[50ms..500ms]
  signal free : Free = -9223372036854775808 @[50ms..500ms]
  signal ratio : Ratio = 0.75 @[50ms..500ms]
  signal ratioI : RatioI = 1 @[50ms..500ms]
  signal speed : Speed = 12.5 @[50ms..500ms]
  signal speedI : SpeedI = 12 @[50ms..500ms]
  signal on : On = true @[50ms..500ms]
  signal onI : OnI = false @[50ms..500ms]
  signal label : Name = \"hi\" @[50ms..500ms]
  signal labelI : NameI = \"ab\" @[50ms..500ms]
  signal labelEmpty : NameI = \"\" @[50ms..500ms]
  signal labelEscaped : Name = \"a\\\"\\n\\\\\" @[50ms..500ms]
  signal brief : Short = \"ab\" @[50ms..500ms]
  signal briefI : ShortI = \"ab\" @[50ms..500ms]
  signal code : Code = \"cd\" @[50ms..500ms]
  signal blob : Blob = \"cd\" @[50ms..500ms]
  signal blobI : BlobI = \"ab\" @[50ms..500ms]
  signal blobEmpty : BlobI = \"\" @[50ms..500ms]
  signal shortBlob : ShortBlob = \"ab\" @[50ms..500ms]
  signal mode : Mode = 2 @[50ms..500ms]
  signal gear : Gear = 1 @[50ms..500ms]
  signal lamp : Lamp = 1 @[50ms..500ms]
  signal limit : LevelI = LIMIT @[50ms..500ms]
  signal greeting : Short = GREETING @[50ms..500ms]
  signal plainLevel : Level @[50ms..500ms]
  signal plainLevelI : LevelI @[50ms..500ms]
  signal plainLabel : NameI @[50ms..500ms]
  signal plainMode : Mode @[50ms..500ms]
  signal carry : Carry @[50ms..500ms]
}
";

/// The package `x.b`: signals of types of another package, one of them through
/// an import alias, in an interface, in an inline service and in an interface
/// that another one nests.
const USING: &str = "package x.b
import x.a.Short as Aliased
interface Far {
  signal level : x.a.Level = 7 @[50ms..500ms]
  signal ratio : x.a.Ratio = 0.75 @[50ms..500ms]
  signal speed : x.a.Speed = 12.5 @[50ms..500ms]
  signal on : x.a.On = true @[50ms..500ms]
  signal brief : Aliased = \"ab\" @[50ms..500ms]
  signal briefI : x.a.ShortI = \"ab\" @[50ms..500ms]
  signal blob : x.a.ShortBlob = \"ab\" @[50ms..500ms]
  signal mode : x.a.Mode = 2 @[50ms..500ms]
  signal plain : x.a.LevelI @[50ms..500ms]
}
service Lone {
  signal brief : x.a.Short = \"cd\" @[50ms..500ms]
}
interface Outer {
  inner : Far
}
";

const PROGRAM: &str = r#"
#![allow(deprecated)]
use generated::x::{a, b};
use ridl_rt::contract::Signal;

macro_rules! init {
    ($descriptor:path) => {
        <$descriptor as Signal>::init()
    };
}

fn main() {
    assert_eq!(init!(a::OwnLevel).get(), 7);
    assert_eq!(init!(a::OwnLevelI).get(), 7);
    assert_eq!(init!(a::OwnSigned).get(), -3);
    assert_eq!(init!(a::OwnFree).get(), i64::MIN);
    assert_eq!(init!(a::OwnRatio).get(), 0.75);
    assert_eq!(init!(a::OwnRatioI).get(), 1.0);
    assert_eq!(init!(a::OwnSpeed).get(), 12.5);
    assert_eq!(init!(a::OwnSpeedI).get(), 12.0);
    assert!(init!(a::OwnOn).get());
    assert!(!init!(a::OwnOnI).get());
    assert_eq!(init!(a::OwnLabel), a::Name::new("hi".into()).unwrap());
    assert_eq!(init!(a::OwnLabelI), a::NameI::new("ab".into()).unwrap());
    assert_eq!(init!(a::OwnLabelEmpty), a::NameI::new("".into()).unwrap());
    assert_eq!(init!(a::OwnLabelEscaped), a::Name::new("a\"\n\\".into()).unwrap());
    assert_eq!(init!(a::OwnBrief), a::Short::new("ab".into()).unwrap());
    assert_eq!(init!(a::OwnBriefI), a::ShortI::new("ab".into()).unwrap());
    assert_eq!(init!(a::OwnCode), a::Code::new("cd".into()).unwrap());
    assert_eq!(init!(a::OwnBlob), a::Blob::new(b"cd".to_vec()).unwrap());
    assert_eq!(init!(a::OwnBlobI), a::BlobI::new(b"ab".to_vec()).unwrap());
    assert_eq!(init!(a::OwnBlobEmpty), a::BlobI::new(Vec::new()).unwrap());
    assert_eq!(init!(a::OwnShortBlob), a::ShortBlob::new(b"ab".to_vec()).unwrap());
    assert_eq!(init!(a::OwnMode), a::Mode::Auto);
    assert_eq!(init!(a::OwnGear), a::Gear::Reverse);
    assert_eq!(init!(a::OwnLamp), a::Lamp::On);
    assert_eq!(init!(a::OwnLimit).get(), 42);
    assert_eq!(init!(a::OwnGreeting), a::Short::new("yo".into()).unwrap());

    // Without a `= value` the signal takes the init value of its type.
    assert_eq!(init!(a::OwnPlainLevel).get(), 0);
    assert_eq!(init!(a::OwnPlainLevelI).get(), 2);
    assert_eq!(init!(a::OwnPlainLabel), a::NameI::new("xy".into()).unwrap());
    assert_eq!(init!(a::OwnPlainMode), a::Mode::Off);

    // The value of a signal does not change the init value of its type, which
    // a field of that type takes.
    let carry = init!(a::OwnCarry);
    assert_eq!((carry.kept.get(), carry.old.get()), (2, 2));
    assert_eq!(a::LevelI::default().get(), 2);

    assert_eq!(init!(b::FarLevel).get(), 7);
    assert_eq!(init!(b::FarRatio).get(), 0.75);
    assert_eq!(init!(b::FarSpeed).get(), 12.5);
    assert!(init!(b::FarOn).get());
    assert_eq!(init!(b::FarBrief), a::Short::new("ab".into()).unwrap());
    assert_eq!(init!(b::FarBriefI), a::ShortI::new("ab".into()).unwrap());
    assert_eq!(init!(b::FarBlob), a::ShortBlob::new(b"ab".to_vec()).unwrap());
    assert_eq!(init!(b::FarMode), a::Mode::Auto);
    assert_eq!(init!(b::FarPlain).get(), 2);
    assert_eq!(init!(b::LoneBrief), a::Short::new("cd".into()).unwrap());
}
"#;

fn write(path: &Path, text: &str) {
    std::fs::write(path, text).expect("the fixture is written");
}

fn check(encodings: &str) {
    let dir = tempfile::tempdir().expect("a temp dir is created");
    let root = dir.path();
    write(
        &root.join("ridl.toml"),
        &format!(
            "[workspace]\nmembers = [\"a\", \"b\"]\n\
             [backend.rust]\nencodings = [{encodings}]\n"
        ),
    );
    for (member, package, source) in [("a", "x.a", DECLARING), ("b", "x.b", USING)] {
        std::fs::create_dir(root.join(member)).expect("the member directory is created");
        write(
            &root.join(member).join("ridl.toml"),
            &format!("[package]\nname = \"{package}\"\nversion = \"1.0.0\"\n"),
        );
        write(&root.join(member).join(format!("{member}.ridl")), source);
    }

    let out = root.join("generated");
    let run = ridlc::run_build(root, &out, &[ridlc::Emit::Rust], ridl_core::Frozen::No)
        .expect("the build runs");
    assert!(!run.has_error(), "{:?}", run.diagnostics);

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
    assert!(
        status.success(),
        "the generated crate must compile with {encodings}"
    );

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
    assert!(
        status.success(),
        "the program must compile with {encodings}"
    );

    let run = Command::new(&binary).output().expect("the program runs");
    assert!(
        run.status.success(),
        "an init value must be the declared one with {encodings}: {}",
        String::from_utf8_lossy(&run.stderr)
    );
}

#[test]
fn a_signal_init_is_its_declared_value_with_flatbuffers() {
    check("\"flatbuffers\"");
}

#[test]
fn a_signal_init_is_its_declared_value_with_proto3() {
    check("\"proto3\"");
}

#[test]
fn a_signal_init_is_its_declared_value_with_podbuf() {
    check("\"podbuf\"");
}

#[test]
fn a_signal_init_is_its_declared_value_with_every_encoding() {
    check("\"flatbuffers\", \"proto3\", \"podbuf\"");
}
