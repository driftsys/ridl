//! The generated `Default` impl of a type that holds a type of another package
//! (typl §5.8). One package and two packages decide the same thing: a type has
//! the impl when every position it contains has an init value, and the value is
//! the declared init of the position where one is written. The one exception is
//! a tuple that an interaction induces, a `...Params` or a `...Reply` struct,
//! which gets no impl when a field has a type of another package itself, or
//! holds one in an array, a map or a nested tuple.
//!
//! The workspace goes through `ridlc::run_build`, as `ridl build` does, and the
//! generated crate is compiled with plain `rustc` and then run.

#[path = "support/rustc.rs"]
mod rustc;

use std::path::Path;
use std::process::Command;

const DECLARING: &str = "package x.a
type Level : integer [-5..10] = 2
type Positive : integer [1..9] = 2
type Ratio : float [0.0..1.0 step 0.25] = 0.5
type Free : integer
type On : boolean
type Name : string [0..8]
type Blob : bytes [0..8]
type Short : string [2..4]
type Plate : string [2..4] = \"AB\"
enum Mode { OFF = 0  ON = 1 }
enumset Bits { A = 0  B = 40 }
struct Inner { level : Level = 4  name : Name }
union First { level : Level  mode : Mode }
struct Pairs { pair : (inner : Inner, level : Level) }
struct NoInit { short : Short }
struct Wraps { inner : NoInit }
union NoInitFirst { inner : NoInit  level : Level }
struct Hold { p : Positive = 7 }
union Choice { p : Positive  q : Level }
struct Old {
  kept : Positive
  /// @deprecated \"read `kept`\"
  old : Positive = 3
  /// @deprecated \"read `kept`\"
  plate : Plate = \"EF\"
  /// @deprecated \"read `kept`\"
  mode : Mode = 1
  /// @deprecated \"read `kept`\"
  maybe : Positive? = 4
}
struct OldStruct {
  kept : Positive
  /// @deprecated \"read `kept`\"
  old : Hold
}
struct OldUnion {
  kept : Positive
  /// @deprecated \"read `kept`\"
  old : Choice
}
struct OldTuple {
  kept : Positive
  /// @deprecated \"read `kept`\"
  old : (p : Positive, q : Level)
}
struct OldArray {
  kept : Positive
  /// @deprecated \"read `kept`\"
  old : [Hold; 2]
}
";

/// The package `x.b`. It names types of `x.a` and of its child `x.b.c`, one of
/// them through an import alias.
const USING: &str = "package x.b
import x.a.Level as Aliased
struct FieldInit { level : x.a.Level = 3 }
struct Scalars {
  aliased : Aliased = 6
  ratio : x.a.Ratio = 0.25
  free : x.a.Free = 7
  on : x.a.On = true
  name : x.a.Name = \"hi\"
  blob : x.a.Blob = \"cd\"
  plate : x.a.Plate = \"EF\"
  mode : x.a.Mode = 1
}
struct Own {
  level : x.a.Level
  plate : x.a.Plate
  inner : x.a.Inner
  first : x.a.First
}
struct Shapes {
  present : x.a.Level? = 3
  absent : x.a.Level?
  twin : [x.a.Level; 2]
  some : [x.a.Level; 1..3]
  byName : [x.a.Name : x.a.Level; 1..2]
  pair : (level : x.a.Level, inner : x.a.Inner)
}
union Pick { bits : x.a.Bits  level : x.a.Level }
union PickStruct { inner : x.a.Inner  bits : x.a.Bits }
union PickUnion { first : x.a.First  bits : x.a.Bits }
union PickEnum { mode : x.a.Mode  bits : x.a.Bits }
union Later { own : FieldInit  level : x.a.Level }
struct Uses { pick : Pick  other : PickStruct }
struct Nested { a : FieldInit  b : Scalars }
struct Up { leaf : x.b.c.Leaf }
/// Spells the name of `x.a.Inner`, which it holds: the two are not a cycle.
struct Inner { inner : x.a.Inner }
struct SameName { inner : Inner  pairs : x.a.Pairs }
/// Has no `Default` impl: `x.a.NoInit` has no init value.
struct NoInits { a : x.a.NoInit  b : x.a.Wraps  c : x.a.NoInitFirst }
struct Hold { p : x.a.Positive = 7 }
union Choice { p : x.a.Positive  q : x.a.Level }
struct Old {
  kept : x.a.Positive
  /// @deprecated \"read `kept`\"
  old : x.a.Positive = 3
  /// @deprecated \"read `kept`\"
  plate : x.a.Plate = \"EF\"
  /// @deprecated \"read `kept`\"
  mode : x.a.Mode = 1
  /// @deprecated \"read `kept`\"
  maybe : x.a.Positive? = 4
}
struct OldStruct {
  kept : x.a.Positive
  /// @deprecated \"read `kept`\"
  old : Hold
}
struct OldUnion {
  kept : x.a.Positive
  /// @deprecated \"read `kept`\"
  old : Choice
}
struct OldTuple {
  kept : x.a.Positive
  /// @deprecated \"read `kept`\"
  old : (p : x.a.Positive, q : x.a.Level)
}
struct OldArray {
  kept : x.a.Positive
  /// @deprecated \"read `kept`\"
  old : [Hold; 2]
}
type Key : string [0..8]
type Val : integer [0..9]
interface Station {
  signal fieldInit : FieldInit @[50ms..500ms]
  signal scalars : Scalars @[50ms..500ms]
  signal own : Own @[50ms..500ms]
  signal shapes : Shapes @[50ms..500ms]
  signal pick : Pick @[50ms..500ms]
  signal uses : Uses @[50ms..500ms]
  signal later : Later @[50ms..500ms]
  signal nested : Nested @[50ms..500ms]
  signal up : Up @[50ms..500ms]
  signal sameName : SameName @[50ms..500ms]
  event noInits : NoInits @[50ms..500ms]
  event old : Old @[50ms..500ms]
  fixed flags : FieldInit
  command set(value : FieldInit) @[..50ms]
  query read(level : x.a.Level) : FieldInit @[..50ms]
  query both() : (low : x.a.Level, high : x.a.Level) @[..50ms]
  query twins() : (twin : [x.a.Level; 2], absent : x.a.Level?) @[..50ms]
  query byValue() : (entries : [Key : x.a.Level; 1..2], absent : x.a.Level?) @[..50ms]
  query byKey() : (entries : [x.a.Name : Val; 1..2], absent : x.a.Level?) @[..50ms]
}
";

/// The package `x.b.c`, which uses types of its parent and of `x.a`.
const CHILD: &str = "package x.b.c
struct Leaf { level : x.a.Level = 6 }
struct Holder {
  pick : x.b.Pick
  other : x.b.PickStruct
  un : x.b.PickUnion
  enumeration : x.b.PickEnum
  later : x.b.Later
}
struct Twice { nested : x.b.Nested  uses : x.b.Uses }
struct Collections {
  optional : x.b.FieldInit?
  twin : [x.b.FieldInit; 2]
  some : [x.b.Pick; 1..3]
  byName : [x.a.Name : x.b.Pick; 1..2]
  pair : (pick : x.b.Pick, field : x.b.FieldInit)
}
union Top { field : x.b.FieldInit  level : x.a.Level }
interface Child {
  signal holder : Holder @[50ms..500ms]
  signal twice : Twice @[50ms..500ms]
  signal collections : Collections @[50ms..500ms]
  signal top : Top @[50ms..500ms]
}
";

/// Asserts the init value of each signal, and that the value reads back under
/// each of the three encodings.
const PROGRAM: &str = r#"
#![allow(deprecated)]
use generated::x::{a, b, b::c};
use ridl_rt::contract::Signal;
use ridl_rt::encoding::{FlatBuffers, Podbuf, Proto3};
use ridl_rt::payload::{Payload, Ref};

macro_rules! round_trip {
    ($ty:ty, $value:expr) => {{
        round_trip!($ty, $value, FlatBuffers);
        round_trip!($ty, $value, Proto3);
        round_trip!($ty, $value, Podbuf);
    }};
    ($ty:ty, $value:expr, $encoding:ty) => {{
        let value: &$ty = $value;
        let mut out = vec![0; <$ty as Payload<$encoding>>::MAX_SIZE];
        let bytes = <$ty as Payload<$encoding>>::encode(value, &mut out).unwrap().bytes;
        let back = Ref::<'_, $ty, $encoding>::verify(bytes).unwrap().decode();
        assert_eq!(&back, value, "{}", stringify!($encoding));
    }};
}

fn podbuf<T: Payload<Podbuf>>(value: &T) -> Vec<u8> {
    let mut out = vec![0; T::MAX_SIZE];
    T::encode(value, &mut out).unwrap().bytes.to_vec()
}

fn level(value: i64) -> a::Level {
    a::Level::new(value).unwrap()
}

fn main() {
    let field_init = <b::StationFieldInit as Signal>::init();
    assert_eq!(field_init.level, level(3));
    round_trip!(b::FieldInit, &field_init);

    let scalars = <b::StationScalars as Signal>::init();
    assert_eq!(scalars.aliased, level(6));
    assert_eq!(scalars.ratio.get(), 0.25);
    assert_eq!(scalars.free.get(), 7);
    assert!(scalars.on.get());
    assert_eq!(scalars.name, a::Name::new("hi".into()).unwrap());
    assert_eq!(scalars.blob, a::Blob::new(b"cd".to_vec()).unwrap());
    assert_eq!(scalars.plate, a::Plate::new("EF".into()).unwrap());
    assert_eq!(scalars.mode, a::Mode::On);
    round_trip!(b::Scalars, &scalars);

    let own = <b::StationOwn as Signal>::init();
    assert_eq!(own.level, level(2));
    assert_eq!(own.plate, a::Plate::default());
    assert_eq!(own.inner.level, level(4));
    assert_eq!(own.first, a::First::Level(level(2)));
    round_trip!(b::Own, &own);

    let shapes = <b::StationShapes as Signal>::init();
    assert_eq!(shapes.present, Some(level(3)));
    assert_eq!(shapes.absent, None);
    assert_eq!(shapes.twin, [level(2), level(2)]);
    assert_eq!(shapes.some, vec![level(2)]);
    assert_eq!(shapes.by_name, vec![(a::Name::default(), level(2))]);
    assert_eq!(shapes.pair.inner.level, level(4));
    round_trip!(b::Shapes, &shapes);

    let pick = <b::StationPick as Signal>::init();
    assert_eq!(pick, b::Pick::Bits(a::Bits::default()));
    round_trip!(b::Pick, &pick);

    let uses = <b::StationUses as Signal>::init();
    assert_eq!(uses.pick, pick);
    round_trip!(b::Uses, &uses);

    let later = <b::StationLater as Signal>::init();
    assert_eq!(later, b::Later::Own(field_init.clone()));
    round_trip!(b::Later, &later);

    let nested = <b::StationNested as Signal>::init();
    assert_eq!(nested.a, field_init);
    assert_eq!(nested.b, scalars);
    round_trip!(b::Nested, &nested);

    let up = <b::StationUp as Signal>::init();
    assert_eq!(up.leaf.level, level(6));
    round_trip!(b::Up, &up);

    let same = <b::StationSameName as Signal>::init();
    assert_eq!(same.inner.inner.level, level(4));
    assert_eq!(same.pairs.pair.level, level(2));
    round_trip!(b::SameName, &same);

    let holder = <c::ChildHolder as Signal>::init();
    assert_eq!(holder.pick, pick);
    assert_eq!(holder.later, later);
    round_trip!(c::Holder, &holder);

    let twice = <c::ChildTwice as Signal>::init();
    assert_eq!(twice.nested, nested);
    round_trip!(c::Twice, &twice);

    let collections = <c::ChildCollections as Signal>::init();
    assert_eq!(collections.optional, None);
    assert_eq!(collections.twin, [field_init.clone(), field_init.clone()]);
    assert_eq!(collections.some, vec![pick.clone()]);
    assert_eq!(collections.pair.field, field_init);
    round_trip!(c::Collections, &collections);

    let top = <c::ChildTop as Signal>::init();
    assert_eq!(top, c::Top::Field(field_init));
    round_trip!(c::Top, &top);

    // A deprecated field is written as its init value, whatever the value
    // holds. The bytes are the bytes of the same declarations in one package,
    // and they read back with the init value.
    let positive = |value| a::Positive::new(value).unwrap();
    let plate = |text: &str| a::Plate::new(text.into()).unwrap();

    macro_rules! old {
        ($ty:ident, $($field:ident : $value:expr),+) => {{
            let one = podbuf(&a::$ty { kept: positive(1), $($field: $value),+ });
            let two = podbuf(&b::$ty { kept: positive(1), $($field: $value),+ });
            assert_eq!(two, one, "the bytes of `{}`", stringify!($ty));
            Ref::<'_, b::$ty, Podbuf>::verify(&two).unwrap().decode()
        }};
    }
    // `Hold`, `Choice` and the tuple struct are types of each package, so
    // each side of a comparison builds its own.
    macro_rules! old_local {
        ($ty:ident, $value:ident) => {{
            let one = podbuf(&a::$ty { kept: positive(1), old: $value!(a) });
            let two = podbuf(&b::$ty { kept: positive(1), old: $value!(b) });
            assert_eq!(two, one, "the bytes of `{}`", stringify!($ty));
            Ref::<'_, b::$ty, Podbuf>::verify(&two).unwrap().decode()
        }};
    }

    let old = old!(Old, old: positive(5), plate: plate("GH"), mode: a::Mode::Off,
        maybe: Some(positive(8)));
    assert_eq!(old.old, positive(3));
    assert_eq!(old.plate, plate("EF"));
    assert_eq!(old.mode, a::Mode::On);
    assert_eq!(old.maybe, Some(positive(4)));

    macro_rules! hold {
        ($p:ident) => {
            $p::Hold { p: positive(5) }
        };
    }
    assert_eq!(old_local!(OldStruct, hold).old.p, positive(7));

    macro_rules! choice {
        ($p:ident) => {
            $p::Choice::Q(level(5))
        };
    }
    assert_eq!(old_local!(OldUnion, choice).old, b::Choice::P(positive(2)));

    macro_rules! tuple {
        ($p:ident) => {
            $p::OldTupleOld { p: positive(5), q: level(5) }
        };
    }
    let tuple = old_local!(OldTuple, tuple).old;
    assert_eq!((tuple.p, tuple.q), (positive(2), level(2)));

    macro_rules! holds {
        ($p:ident) => {
            [$p::Hold { p: positive(5) }, $p::Hold { p: positive(6) }]
        };
    }
    let holds = old_local!(OldArray, holds).old;
    assert_eq!(holds.map(|hold| hold.p), [positive(7), positive(7)]);
}
"#;

fn write(path: &Path, text: &str) {
    std::fs::write(path, text).expect("the fixture is written");
}

#[test]
fn a_type_that_holds_a_type_of_another_package_gets_the_same_default() {
    let dir = tempfile::tempdir().expect("a temp dir is created");
    let root = dir.path();
    write(
        &root.join("ridl.toml"),
        "[workspace]\nmembers = [\"a\", \"b\", \"c\"]\n\
         [backend.rust]\nencodings = [\"flatbuffers\", \"proto3\", \"podbuf\"]\n",
    );
    for (member, package, source) in [
        ("a", "x.a", DECLARING),
        ("b", "x.b", USING),
        ("c", "x.b.c", CHILD),
    ] {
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

    // No generated code calls the `Default` of a tuple that an interaction
    // induces, so these replies get none: each needs a value of a type of
    // another package, directly, in an array element, in a map value or in a
    // map key.
    let using = std::fs::read_to_string(out.join("x.b.rs")).expect("the module is read");
    for reply in ["Both", "Twins", "ByValue", "ByKey"] {
        assert!(
            using.contains(&format!("struct Station{reply}Reply")),
            "{reply}"
        );
        assert!(
            !using.contains(&format!("Default for Station{reply}Reply")),
            "{reply} has a `Default` impl"
        );
    }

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
        "an init value must be the declared one: {}",
        String::from_utf8_lossy(&run.stderr)
    );
}
