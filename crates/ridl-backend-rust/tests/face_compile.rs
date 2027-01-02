//! Compile proofs of the emitted face over sources the checked-in fixture does
//! not hold: the face is emitted from an inline ridl source, written to a
//! temporary directory, and checked with a bare `rustc` that links `ridl-rt`,
//! the way the codec proofs in `flatbuffers_roundtrip.rs` compile emitted
//! code. What is proven is that the source compiles, not what it does; the
//! round trips in `interaction_face.rs` are the behavioural proofs.

#[path = "support/rustc.rs"]
mod rustc;

#[path = "support/podbuf.rs"]
mod podbuf;

use ridl_backend_rust::{WireEncoding, generate_face_with, generate_pipeline};

/// Emits the face of `source` and checks it as a library crate
/// (`--emit=metadata -D warnings`), panicking with rustc's diagnostics when it
/// does not compile. It is checked twice: with the `std` cfg on, against a
/// `ridl-rt` built with `std`, so the `blocking` module is part of what is
/// checked; and with the cfg off, against a `ridl-rt` built without `std`,
/// so an item the emitter leaves outside `cfg(feature = "std")` — the
/// `blocking` module, which names `ridl_rt::task::block_on`, or the call
/// future's `sent()`, which only that module calls and which is dead code
/// without it — fails the build.
fn face_compiles(name: &str, source: &str) {
    face_compiles_with(name, source, "");
}

/// [`face_compiles`], with `consumer` — Rust source of a module that uses the
/// face — appended to the emitted face before it is checked, so a proof can
/// cover what a consumer writes and not only what the emitter writes.
fn face_compiles_with(name: &str, source: &str, consumer: &str) {
    for std in [true, false] {
        let (face, compiled) = compile_face(name, source, consumer, std);
        assert!(
            compiled.status.success(),
            "the emitted face must compile with the std cfg {}, rustc said:\n{}\nsource:\n{face}",
            if std { "on" } else { "off" },
            String::from_utf8_lossy(&compiled.stderr)
        );
    }
}

/// One `rustc` check of the face of `source` with `consumer` appended, with
/// the `std` cfg on or off, returning the source checked and rustc's output,
/// so a proof can expect a failure as well as a success.
fn compile_face(
    name: &str,
    source: &str,
    consumer: &str,
    std: bool,
) -> (String, std::process::Output) {
    compile_face_in(name, source, consumer, std, &[WireEncoding::FlatBuffers])
}

/// [`compile_face`], with the face emitted for `encodings`.
fn compile_face_in(
    name: &str,
    source: &str,
    consumer: &str,
    std: bool,
    encodings: &[WireEncoding],
) -> (String, std::process::Output) {
    compile_face_allowing(name, source, consumer, std, encodings, &[])
}

/// [`compile_face_in`], leaving the diagnostics whose codes `allowed` names
/// out of the errors that fail the proof.
fn compile_face_allowing(
    name: &str,
    source: &str,
    consumer: &str,
    std: bool,
    encodings: &[WireEncoding],
    allowed: &[&str],
) -> (String, std::process::Output) {
    compile_face_with_driver(
        "rustc", "2024", name, source, consumer, std, encodings, allowed,
    )
}

/// [`compile_face_allowing`], with the compiler `driver`: `rustc`, or
/// `clippy-driver`, which takes the same arguments and adds clippy's default
/// lints, so `-D warnings` also fails on a clippy warning.
#[allow(clippy::too_many_arguments)]
fn compile_face_with_driver(
    driver: &str,
    edition: &str,
    name: &str,
    source: &str,
    consumer: &str,
    std: bool,
    encodings: &[WireEncoding],
    allowed: &[&str],
) -> (String, std::process::Output) {
    let output = ridlc::compile(&format!("{name}.ridl"), source);
    // Errors only: a call with no response bound draws RIDL-112, a warning,
    // and such a call is one of the shapes proven here. A code in `allowed`
    // is left out as well.
    let errors: Vec<_> = output
        .diagnostics
        .iter()
        .filter(|diagnostic| matches!(diagnostic.severity, ridl_core::diag::Severity::Error))
        .filter(|diagnostic| !allowed.contains(&diagnostic.code.as_str()))
        .collect();
    assert!(
        errors.is_empty(),
        "{name}.ridl must compile with no error, got: {errors:?}"
    );
    let mut face = generate_face_with(&output.package, encodings)
        .expect("generate_face_with")
        .rust_source;
    face.push_str(consumer);

    let dir = tempfile::tempdir().expect("a temp dir is created");
    let source_path = dir.path().join(format!("{name}.rs"));
    std::fs::write(&source_path, &face).expect("the generated source is written");
    let ridl_rt = if std {
        rustc::ridl_rt_rlib(dir.path())
    } else {
        rustc::ridl_rt_rlib_without_std(dir.path())
    };
    let mut command = std::process::Command::new(driver);
    command.args([
        "--edition",
        edition,
        "--crate-type",
        "lib",
        "--emit=metadata",
        "-D",
        "warnings",
    ]);
    if std {
        command.arg("--cfg").arg(r#"feature="std""#);
    }
    let compiled = command
        .arg("-o")
        .arg(dir.path().join(format!("lib{name}_std_{std}.rmeta")))
        .arg("--extern")
        .arg(format!("ridl_rt={}", ridl_rt.display()))
        .arg(&source_path)
        .output()
        .expect("rustc must be installed and runnable for this test to be meaningful");
    (face, compiled)
}

/// An `internal` interface over `internal` payload types, beside a public
/// interface over a public type. The package-private interface gets no face:
/// a face is public API, and its signatures would name `pub(crate)` types
/// (E0446), so the emitted crate compiles only because no face is written.
const INTERNAL_BESIDE_PUBLIC: &str = r#"
package face.hidden

type Level : integer [0..100]
internal type Raw : integer [0..1000]
internal struct Frame { ticks: Raw }

interface Summary {
  signal level: Level @10ms
  command setLevel(level: Level) @[..50ms]
}

internal interface Diagnostics {
  signal ticks: Raw @10ms
  event frame: Frame @[100ms..1s]
  command reset(arg: Raw) @[..50ms]
  query read(arg: Raw): Frame @[..50ms]
}
"#;

/// A signal, an event, a command and a query whose payloads are between 43,000
/// and 47,000 bytes, as a `[limits.interaction]` entry of up to 65,280 bytes
/// allows, get a face that compiles, and each payload's buffer is its full
/// worst-case size, not the default ceiling of its kind (ADR-0030 decision 5).
/// A distinct payload type for each member pins the buffer of each kind. A
/// source with no manifest has no entry to raise a member, so RIDL-157 is
/// allowed here.
#[test]
fn a_face_with_members_above_16128_bytes_compiles_with_full_size_buffers() {
    // The FlatBuffers size of a named `bytes [0..N]` payload is N + 57.
    let payloads = [
        ("Sig", 47_000, "signal blob: Sig @[10ms..100ms]"),
        ("Ev", 46_000, "event ev: Ev @[10ms..100ms]"),
        ("Cmd", 45_000, "command cmd(data: Cmd) @[..1s]"),
        ("Req", 44_000, "query ask(data: Req): Rep @[..1s]"),
        ("Rep", 43_000, ""),
    ];
    let mut source = String::from("package big\n");
    for (name, bound, _) in payloads {
        source.push_str(&format!("type {name}: bytes [0..{bound}]\n"));
    }
    source.push_str("interface Big {\n");
    for (_, _, member) in payloads {
        source.push_str(&format!("  {member}\n"));
    }
    source.push_str("}\n");
    for std in [true, false] {
        let (face, compiled) = compile_face_allowing(
            "big_members",
            &source,
            "",
            std,
            &[WireEncoding::FlatBuffers],
            &["RIDL-157"],
        );
        assert!(
            compiled.status.success(),
            "the emitted face must compile, rustc said:\n{}\nsource:\n{face}",
            String::from_utf8_lossy(&compiled.stderr)
        );
    }
    let output = ridlc::compile("big_members.ridl", &source);
    let generated = generate_pipeline(&output.package, &[WireEncoding::FlatBuffers], false, &[])
        .expect("generate_pipeline");
    for (name, bound, _) in payloads {
        let literal = format!("const BUFFER: Self::Buffer = [0u8; {}usize];", bound + 57);
        assert!(
            generated.rust_source.contains(&literal),
            "the buffer of `{name}` is {} bytes:\n{}",
            bound + 57,
            generated.rust_source
        );
    }
}

/// Interactions named `loop`, `while`, `mod` and `move` keep raw identifiers
/// for their methods, and every helper function joined to those names spells the
/// plain name: `send_loop`, not `send_r#loop`, which is not an identifier
/// (driftsys/ridl#863).
#[test]
fn an_interaction_named_with_a_rust_keyword_compiles() {
    face_compiles_with(
        "keyword_interactions",
        r#"
package face.keywords

type Level : integer [0..100]

interface Panel {
  signal mod: Level @10ms
  event move: Level @[100ms..1s]
  command loop(level: Level) @[..50ms]
  query while(level: Level): Level @[..50ms]
}
"#,
        &format!(
            r#"
pub mod consumer {{
    use super::panel::prelude::*;

    pub fn client<P>(port: P, level: super::Level)
    where
        P: {CLIENT_BOUNDS},
        super::Panel: ::ridl_rt::contract::Sizes<P::Encoding>,
        super::Level: ::ridl_rt::payload::Payload<P::Encoding>,
    {{
        let mut client: super::panel::Client<P> = Bind::new(port);
        let _ = client.r#mod();
        let _ = super::panel::Subscribe::subscribe_move(&mut client);
        let _ = client.r#loop(level);
        let _ = client.r#while(level);
    }}

    pub fn publisher<W>(port: W, level: super::Level)
    where
        W: {PUBLISHER_BOUNDS},
        super::Panel: ::ridl_rt::contract::Sizes<W::Encoding>,
        super::Level: ::ridl_rt::payload::Payload<W::Encoding>,
    {{
        let mut publisher: super::panel::Publisher<W> = Bind::new(port);
        let _ = publisher.r#mod(level);
        let _ = publisher.r#move(level);
        let _ = super::panel::Invalidate::invalidate_mod(&mut publisher);
    }}

    #[cfg(feature = "std")]
    pub fn blocking<P>(port: P, level: super::Level)
    where
        P: {CLIENT_BOUNDS},
        super::Panel: ::ridl_rt::contract::Sizes<P::Encoding>,
        super::Level: ::ridl_rt::payload::Payload<P::Encoding>,
    {{
        let mut client: super::panel::blocking::Client<P> = Bind::new(port);
        let _ = client.r#mod();
        let _ = client.subscribe_move();
        let _ = client.r#loop(level);
        let _ = client.r#while(level);
    }}
}}
"#
        ),
    );
}

/// Every face names its interface descriptor and its side: the bounds below
/// fail to compile when a face lacks the `Face` impl, names another interface,
/// or lacks the `ProviderFace` impl (`Publisher`) or the `ConsumerFace` impl
/// (`Client` and `blocking::Client`).
#[test]
fn every_face_names_its_interface_type() {
    face_compiles_with(
        "face_names_interface",
        r#"
package face.named

type Level : integer [0..100]

interface Panel {
  signal level: Level @10ms
  event move: Level @[100ms..1s]
}
"#,
        r#"
pub mod consumer {
    fn names_panel<F: ::ridl_rt::face::Face<Interface = super::Panel>>() {}
    fn provides_panel<F: ::ridl_rt::face::ProviderFace<Interface = super::Panel>>() {}
    fn consumes_panel<F: ::ridl_rt::face::ConsumerFace<Interface = super::Panel>>() {}

    pub fn faces<P, W>()
    where
        P: ::ridl_rt::port::Encoded
            + ::ridl_rt::port::SignalReader
            + ::ridl_rt::port::EventSource
            + ::ridl_rt::port::Wakeable,
        W: ::ridl_rt::port::Encoded
            + ::ridl_rt::port::SignalWriter
            + ::ridl_rt::port::EventSink,
        super::Panel: ::ridl_rt::contract::Sizes<P::Encoding>
            + ::ridl_rt::contract::Sizes<W::Encoding>,
        super::Level: ::ridl_rt::payload::Payload<P::Encoding>
            + ::ridl_rt::payload::Payload<W::Encoding>,
    {
        names_panel::<super::panel::Client<P>>();
        names_panel::<super::panel::Publisher<W>>();
        consumes_panel::<super::panel::Client<P>>();
        provides_panel::<super::panel::Publisher<W>>();
    }

    #[cfg(feature = "std")]
    pub fn blocking<P>()
    where
        P: ::ridl_rt::port::Encoded
            + ::ridl_rt::port::SignalReader
            + ::ridl_rt::port::EventSource
            + ::ridl_rt::port::Wakeable,
        super::Panel: ::ridl_rt::contract::Sizes<P::Encoding>,
        super::Level: ::ridl_rt::payload::Payload<P::Encoding>,
    {
        names_panel::<super::panel::blocking::Client<P>>();
        consumes_panel::<super::panel::blocking::Client<P>>();
    }
}
"#,
    );
}

#[test]
fn an_internal_interface_beside_a_public_one_compiles() {
    face_compiles("hidden", INTERNAL_BESIDE_PUBLIC);
}

/// An `internal` interface that nests a public interface: the marker type of
/// its nested member is crate-visible, like the descriptor of the interface,
/// and the crate compiles under `-D warnings`.
const INTERNAL_NESTING: &str = r#"
package face.hidden_nest

type Level : integer [0..100]

interface Widget {
  signal level: Level @10ms
}

internal interface Screen {
  slots : [Widget; 2]
}
"#;

#[test]
fn a_nested_member_of_an_internal_interface_has_a_crate_visible_marker() {
    face_compiles("hidden_nest", INTERNAL_NESTING);
    let (face, _) = compile_face("hidden_nest_text", INTERNAL_NESTING, "", true);
    assert!(
        face.contains("pub(crate) struct ScreenSlots;"),
        "the marker of the nested member is crate-visible:\n{face}"
    );
    assert!(
        !face.contains("pub struct ScreenSlots"),
        "no marker of the internal interface is public:\n{face}"
    );
}

/// The face of an `internal` interface is absent, and the public interface
/// beside it keeps its face. The descriptors of the internal interface stay,
/// crate-visible, because the catalog describes it whether or not it has a face.
#[test]
fn an_internal_interface_gets_no_face_module() {
    let (face, _) = compile_face("hidden_text", INTERNAL_BESIDE_PUBLIC, "", true);
    assert!(
        face.contains("pub mod summary {"),
        "the public interface keeps its face:\n{face}"
    );
    for absent in ["mod diagnostics", "__RIDL_NO_FACE"] {
        assert!(
            !face.contains(absent),
            "an internal interface emits no `{absent}`:\n{face}"
        );
    }
    assert!(
        face.contains("pub(crate) struct Diagnostics;"),
        "the descriptor of the internal interface is crate-visible:\n{face}"
    );
    assert!(
        face.contains("#[allow(dead_code)]\npub(crate) struct Diagnostics;"),
        "the crate-visible descriptor allows dead code:\n{face}"
    );
    assert!(
        !face.contains("pub struct Diagnostics"),
        "no descriptor of the internal interface is public:\n{face}"
    );
}

/// The path `ridl build --emit rust` takes is `generate_pipeline`, which skips
/// an interface it refuses instead of failing. An internal interface gets no
/// face there either, and no skip note: the note marks a refusal.
#[test]
fn an_internal_interface_gets_no_face_through_the_pipeline() {
    let output = ridlc::compile("hidden_pipeline.ridl", INTERNAL_BESIDE_PUBLIC);
    let generated = generate_pipeline(&output.package, &[WireEncoding::FlatBuffers], false, &[])
        .expect("generate_pipeline");
    let source = generated.rust_source;
    assert!(source.contains("pub mod summary {"), "{source}");
    for absent in ["mod diagnostics", "__RIDL_NO_FACE"] {
        assert!(!source.contains(absent), "no `{absent}`:\n{source}");
    }
    assert!(
        source.contains("#[allow(dead_code)]\npub(crate) struct Diagnostics;"),
        "the crate-visible descriptor allows dead code:\n{source}"
    );
    assert!(!source.contains("pub struct Diagnostics"), "{source}");
}

/// A command with one parameter stream has a descriptor, call/sink pair,
/// and consumer even when it is the interface's only member.
#[test]
fn a_command_with_a_stream_parameter_has_a_descriptor_and_a_call_sink_pair() {
    let source = r#"
package face.shape

type Level : integer [0..100]

interface Wide {
  command set(samples: <Level>) @[..50ms]
}
"#;
    let output = ridlc::compile("shape.ridl", source);
    let generated = generate_pipeline(&output.package, &[WireEncoding::FlatBuffers], false, &[])
        .expect("generate_pipeline");
    let text = generated.rust_source;
    assert!(!text.contains("__RIDL_NO_FACE_"), "{text}");
    assert!(text.contains("pub struct WideSet;"), "{text}");
    assert!(text.contains("pub mod wide"), "{text}");
    assert!(text.contains("pub struct SetSink<"), "{text}");
    face_compiles("command_stream", source);
}

/// A query with a stream parameter has a descriptor and a call/sink pair.
/// Queries whose only stream is their reply have a
/// face for named elements, bytes and text beside the other members.
#[test]
fn upload_queries_and_reply_streams_have_their_own_face_values() {
    let source = r#"
package face.query_shape

type Level : integer [0..100]

interface Wide {
  signal level: Level @10ms
  query read(samples: <Level>): Level @[..50ms]
  query history(limit: Level): <Level> @[..50ms]
  query dump(limit: Level): <bytes> @[..50ms]
  query notes(limit: Level): <string> @[..50ms]
}
"#;
    let output = ridlc::compile("query_shape.ridl", source);
    let generated = generate_pipeline(&output.package, &[WireEncoding::FlatBuffers], false, &[])
        .expect("generate_pipeline");
    let text = generated.rust_source;
    assert!(!text.contains("__RIDL_NO_FACE_"), "{text}");
    assert!(text.contains("pub struct WideRead;"), "{text}");
    assert!(text.contains("pub struct WideHistory;"), "{text}");
    assert!(text.contains("pub struct WideDump;"), "{text}");
    assert!(text.contains("pub struct WideNotes;"), "{text}");
    assert!(text.contains("pub mod wide"), "{text}");
    assert!(text.contains("pub struct ReadCall<"), "{text}");
    assert!(text.contains("pub struct ReadSink<"), "{text}");
    assert!(text.contains("fn history("), "{text}");
    assert!(text.contains("pub struct HistoryStream<"), "{text}");
    assert!(text.contains("fn dump("), "{text}");
    assert!(text.contains("pub struct DumpStream<"), "{text}");
    assert!(text.contains("fn notes("), "{text}");
    assert!(text.contains("pub struct NotesStream<"), "{text}");
    // The emitted face compiles with the std cfg on and off.
    face_compiles("query_shape", source);
}

/// A streamed member beside an unsupported fixed payload does not change
/// the interface's skip reason: the fixed payload is still the refusal.
#[test]
fn a_stream_member_does_not_change_the_skip_note_of_an_interface() {
    let note = |members: &str| {
        let source = format!(
            "package face.stream_note\n\ntype Level : integer [0..100]\n\n\
             interface Wide {{\n{members}\n}}\n"
        );
        let output = ridlc::compile("stream_note.ridl", &source);
        let text = generate_pipeline(&output.package, &[WireEncoding::FlatBuffers], false, &[])
            .expect("generate_pipeline")
            .rust_source;
        let at = text
            .find("__RIDL_NO_FACE_Wide")
            .unwrap_or_else(|| panic!("the interface is skipped:\n{text}"));
        let start = text[..at]
            .rfind("/// Interface `Wide`")
            .expect("the note starts");
        text[start..at].to_string()
    };
    let alone = note("  fixed blades: [Level; 4]");
    let with_stream =
        note("  fixed blades: [Level; 4]\n  query history(limit: Level): <Level> @[..50ms]");
    assert_eq!(alone, with_stream);
}

/// A public query with one named parameter and a fallible reply reaches the
/// query arm of `face_gap`'s match through its reply operand alone, so it gets
/// the call-shape owner line, not the unowned one. A tuple reply is carried by
/// its induced reply struct; a `T | E` is a sum, which induces nothing.
#[test]
fn a_public_query_with_an_inline_reply_leaves_the_call_shape_note() {
    let source = r#"
package face.query_reply

type Level : integer [0..100]

type Fault : integer [0..10]

interface Wide {
  query read(first: Level): Level | Fault @[..50ms]
}
"#;
    let output = ridlc::compile("query_reply.ridl", source);
    let generated = generate_pipeline(&output.package, &[WireEncoding::FlatBuffers], false, &[])
        .expect("generate_pipeline");
    let text = generated.rust_source;
    assert!(
        text.contains("carries no generated interaction face"),
        "{text}"
    );
    let owner = &text[text
        .find("A call the face cannot carry")
        .unwrap_or_else(|| panic!("the call-shape owner line:\n{text}"))..];
    assert!(owner.contains("to get a face"), "{text}");
    assert!(!text.contains("driftsys/ridl"), "{text}");
    assert!(!text.contains("No tracking issue owns this one"), "{text}");
}

/// A query with a stream parameter and a fallible reply is left out of the
/// face, but its descriptor is still refused for the reply, so the interface
/// is skipped with the call-shape owner line, as the same query without the
/// stream parameter is.
#[test]
fn a_stream_query_with_an_inline_reply_leaves_the_call_shape_note() {
    let source = r#"
package face.stream_query_reply

type Level : integer [0..100]

type Fault : integer [0..10]

interface Wide {
  signal level : Level @10ms
  query lookup(samples: <Level>): Level | Fault @[..50ms]
}
"#;
    let output = ridlc::compile("stream_query_reply.ridl", source);
    let generated = generate_pipeline(&output.package, &[WireEncoding::FlatBuffers], false, &[])
        .expect("generate_pipeline");
    let text = generated.rust_source;
    assert!(
        text.contains("carries no generated interaction face"),
        "{text}"
    );
    assert!(
        text.contains("A call the face cannot carry"),
        "the call-shape owner line:\n{text}"
    );
}

/// An internal interface whose descriptors are refused for a contract clause
/// leaves the internal note: the descriptors headline, the clause reason, and
/// the internal owner line in place of the clause owner. Its trailer does not
/// say that a face is built on the descriptors, because the interface has no
/// face.
#[test]
fn an_internal_interface_refused_for_a_clause_leaves_the_internal_note() {
    let source = r#"
package face.internal_clause

type Level : integer [0..100]

interface Summary {
  signal level: Level @10ms
}

internal interface Guarded {
  command set(arg: Level) [
    require arg > 10 || arg + 1 < 5
  ] @[..50ms]
}
"#;
    let output = ridlc::compile("internal_clause.ridl", source);
    let generated = generate_pipeline(&output.package, &[WireEncoding::FlatBuffers], false, &[])
        .expect("generate_pipeline");
    let text = generated.rust_source;
    let note = text
        .split("const __RIDL_NO_FACE_Guarded")
        .next()
        .expect("the note precedes its constant");
    let note = &note[note
        .rfind("Interface `Guarded`")
        .unwrap_or_else(|| panic!("the note's headline:\n{text}"))..];
    assert!(
        note.contains("carries no generated interaction descriptors"),
        "{note}"
    );
    assert!(note.contains("cannot translate contract clause"), "{note}");
    assert!(
        note.contains("The interface is `internal`, so it has no face in any case"),
        "{note}"
    );
    for absent in [
        "carries no generated interaction face",
        "driftsys/ridl#704",
        "which the face is built on",
    ] {
        assert!(!note.contains(absent), "no `{absent}`:\n{note}");
    }
    assert!(note.contains("Nothing else is refused: the"), "{note}");
    assert!(note.contains("\"The consumer face\""), "{note}");
    assert!(!note.contains("design rule 2"), "{note}");
    assert!(text.contains("pub mod summary {"), "{text}");
}

/// An internal interface has no face module, but its descriptors are still
/// emitted, so it still claims their names: a declaration named like one of
/// them is refused, as it is for a public interface.
#[test]
fn an_internal_interface_still_claims_its_descriptor_names() {
    let source = r#"
package face.internal_claims

type CabinTemperature : integer [-40..85]

internal interface Cabin {
  signal temperature: CabinTemperature @10ms
}
"#;
    let output = ridlc::compile("internal_claims.ridl", source);
    let err = generate_pipeline(&output.package, &[WireEncoding::FlatBuffers], false, &[])
        .expect_err("the descriptor name collides with a declaration");
    for part in [
        "`CabinTemperature`",
        "member `temperature`",
        "interface `Cabin`",
    ] {
        assert!(err.message.contains(part), "no {part} in: {}", err.message);
    }
}

/// The interface-level descriptor of an internal interface is claimed too:
/// the internal interface `HornActive` and the member `active` of the public
/// `Horn` both name `HornActive`, and the pair is refused.
#[test]
fn an_internal_interface_still_claims_its_interface_descriptor_name() {
    let source = r#"
package face.internal_iface_claim

type Level : integer [0..100]

interface Horn {
  signal active: Level @10ms
}

internal interface HornActive {
  signal level: Level @10ms
}
"#;
    let output = ridlc::compile("internal_iface_claim.ridl", source);
    let err = generate_pipeline(&output.package, &[WireEncoding::FlatBuffers], false, &[])
        .expect_err("the interface descriptor collides with a member descriptor");
    for part in [
        "`HornActive`",
        "the descriptor of interface `HornActive`",
        "member `active`",
    ] {
        assert!(err.message.contains(part), "no {part} in: {}", err.message);
    }
}

/// An internal interface claims no face-module name, so its `snake_case` name
/// can equal another interface's without a collision.
#[test]
fn an_internal_interface_claims_no_face_module_name() {
    let source = r#"
package face.claims

type Level : integer [0..100]

interface HttpServer {
  signal level: Level @10ms
}

internal interface HTTPServer {
  signal level: Level @10ms
}
"#;
    let output = ridlc::compile("claims.ridl", source);
    generate_pipeline(&output.package, &[WireEncoding::FlatBuffers], false, &[])
        .expect("the internal interface claims no face module");
    generate_face_with(&output.package, &[WireEncoding::FlatBuffers]).expect("generate_face_with");
}

/// A ridl member or parameter may carry a name the emitter uses for a local
/// of its own. The async face put `port`, `deadline`, `this` and
/// `cx` beside a binding that carries the ridl parameter's name, in the call
/// method, the call future's `poll` and the internal send; each of the four
/// compiled before it. Those three bodies now rebind the ridl-named argument
/// to an emitter-owned name first, and the internal send names its port
/// parameter the same way, with the `__` prefix the codec's own locals use
/// (`__p`, `__v`). The blocking module's deadline helper is a module-level
/// function, and a parameter named `deadlineAfter` is bound as `deadline_after`
/// in the method body, so the function is `__deadline_after` for the same
/// reason. The generated `dispatch` has the same treatment; its cases follow.
#[test]
fn a_call_parameter_named_like_a_future_local_compiles() {
    face_compiles(
        "names",
        r#"
package face.names

type Level : integer [0..100]
type Window : integer [0..100000]
type Average : integer [0..1000]

interface Names {
  command port(port: Level) @[..50ms]
  command deadline(deadline: Level)
  query this(this: Window): Average @[..50ms]
  query cx(cx: Window): Average
  command deadlineAfter(deadlineAfter: Level)
}
"#,
    );
}

/// The generated `dispatch` binds a claim's decoded argument next to its own
/// parameters and locals. Before issue #570 it bound the argument under the
/// ridl parameter's own name, so a parameter named like one of them failed
/// to compile; it now binds the argument as `__arg`, which no ridl identifier
/// can be. These six are the names that collided: the parameters `h`, `p`
/// and `buf`, and the locals `claim`, `accepted` and `reply`. `h`, `p` and
/// `claim` collided in both arms, `accepted` in the command arm only, and
/// `buf` and `reply` in the query arm only. Each name is a parameter of one
/// command (`set<Name>`) and of one query (`read<Name>`), so the generated
/// source that the failure message prints shows which arm failed. One face
/// holds every case, because each `face_compiles` call builds ridl-rt twice.
#[test]
fn a_call_parameter_named_like_a_dispatch_local_compiles() {
    let members: String = ["claim", "h", "accepted", "buf", "p", "reply"]
        .iter()
        .map(|param| {
            let suffix = format!("{}{}", param[..1].to_uppercase(), &param[1..]);
            format!(
                "  command set{suffix}({param}: Level) @[..50ms]\n  \
                 query read{suffix}({param}: Window): Average @[..50ms]\n"
            )
        })
        .collect();
    face_compiles(
        "dispatch_locals",
        &format!(
            r#"
package face.dispatchlocals

type Level : integer [0..100]
type Window : integer [0..100000]
type Average : integer [0..1000]

interface Dispatch {{
{members}}}
"#
        ),
    );
}

/// The face's fixed methods are trait methods, and its member methods are
/// inherent (ADR-0023 decision 7, driftsys/ridl#580): a member whose snake
/// case equals a fixed name — `new`, `next_event`, `with_timeout`,
/// `set_timeout`, `commit` — or a derived name of another member —
/// `subscribe_<event>`, `invalidate_<signal>` — compiles, because Rust gives a
/// trait its own namespace. Before decision 7 every one of these was rustc
/// E0592. One case per name; the member's kind is chosen so that the name
/// lands on the type whose fixed method it collides with: a signal is read by
/// both clients and set by the publisher, a command reaches both clients, and
/// the blocking client exists only when something waits, which is why each
/// source declares an event.
///
/// Each case also compiles a consumer with the interface's `prelude` in scope
/// that dot-calls the member and reaches the fixed operation through the
/// trait's path. The member is told apart from the trait method by its
/// arguments and its result: a command takes `level`, a signal set takes
/// `level`, a signal read returns a `Sample`, and no trait method does. What
/// the dot call reaches follows Rust's method probe, which tries the
/// receiver by value before `&` and before `&mut`, and at each step an
/// inherent method before a trait method: a member takes `&self` or
/// `&mut self`; `Bind::new` takes no receiver and is reached by a path call,
/// and every other trait method takes `&mut self` except
/// `Timeout::with_timeout`, which takes `self`. So the member keeps the dot
/// call for every name but `with_timeout`, where the by-value step comes
/// first and the trait method wins on a client held by value; the consumer
/// reaches that member through the inherent path
/// `blocking::Client::with_timeout(&mut client, level)`, and the dot call
/// reaches it again through a `&mut` borrow of the client, whose own type is
/// the first candidate.
fn fixed_name_face(members: &str) -> String {
    format!(
        r#"
package face.fixednames

type Level : integer [0..100]
type Temperature : integer [-40..85]

struct Warning {{
  code : Level
}}

interface Cabin {{
  signal  temperature : Temperature @10ms
  event   warning     : Warning @[100ms..1s]
{members}}}
"#
    )
}

/// The bounds of `Cabin`'s two clients in [`fixed_name_face`], with a command
/// declared; a case without one names a superset, which is accepted.
const CLIENT_BOUNDS: &str = "::ridl_rt::port::Encoded \
    + ::ridl_rt::port::SignalReader \
    + ::ridl_rt::port::EventSource \
    + ::ridl_rt::port::Caller \
    + ::ridl_rt::port::Clock \
    + ::ridl_rt::port::Wakeable";

/// The bounds of `Cabin`'s publisher in [`fixed_name_face`].
const PUBLISHER_BOUNDS: &str = "::ridl_rt::port::Encoded \
    + ::ridl_rt::port::SignalWriter \
    + ::ridl_rt::port::EventSink";

/// The predicates that tie the face of [`fixed_name_face`]'s `Cabin` to the
/// encoding of its port, with `PORT` standing for the port type parameter:
/// the interface's `Sizes` bound, and one `Payload` bound per payload type
/// the face encodes or decodes — `Level`, `Temperature` and `Warning`. A
/// trait's `where` clause is not assumed by its users, so a consumer that is
/// itself generic over the port restates these; a consumer over a concrete
/// port writes none.
const FACE_WHERE: &str = "super::Cabin: ::ridl_rt::contract::Sizes<PORT::Encoding>,
        super::Level: ::ridl_rt::payload::Payload<PORT::Encoding>,
        super::Temperature: ::ridl_rt::payload::Payload<PORT::Encoding>,
        super::Warning: ::ridl_rt::payload::Payload<PORT::Encoding>";

/// [`FACE_WHERE`] with the port type parameter named `port`.
fn face_where(port: &str) -> String {
    FACE_WHERE.replace("PORT", port)
}

/// A signal named `new` is a read on both clients and a setter on the
/// publisher: it meets `Bind::new` on all three types. `Client::new(port)` is
/// the member, so the consumer binds through `Bind`'s path; the dot call
/// `client.new()` is the read, and `publisher.new(level)` the set.
#[test]
fn a_member_named_new_compiles() {
    let client_where = face_where("P");
    let publisher_where = face_where("W");
    face_compiles_with(
        "member_new",
        &fixed_name_face("  signal new : Level @10ms\n"),
        &format!(
            r#"
pub mod consumer {{
    use super::cabin::prelude::*;

    pub fn client<P>(port: P)
    where
        P: {CLIENT_BOUNDS},
        {client_where},
    {{
        let client = <super::cabin::Client<P> as Bind>::new(port);
        let _: ::core::result::Result<::ridl_rt::sample::Sample<super::Level>, ::ridl_rt::port::ReadError> =
            client.new();
    }}

    pub fn publisher<W>(port: W, level: super::Level)
    where
        W: {PUBLISHER_BOUNDS},
        {publisher_where},
    {{
        let mut publisher: super::cabin::Publisher<W> = Bind::new(port);
        let _: ::core::result::Result<(), ::ridl_rt::port::WriteError> = publisher.new(level);
    }}

    #[cfg(feature = "std")]
    pub fn blocking<P>(port: P)
    where
        P: {CLIENT_BOUNDS},
        {client_where},
    {{
        let client = <super::cabin::blocking::Client<P> as Bind>::new(port);
        let _: ::core::result::Result<::ridl_rt::sample::Sample<super::Level>, ::ridl_rt::port::ReadError> =
            client.new();
    }}
}}
"#
        ),
    );
}

/// A signal named `commit` is a setter on the publisher: it meets
/// `Publish::commit`. `publisher.commit(level)` is the member, and
/// `Publish::commit(&mut publisher)` the face's.
#[test]
fn a_member_named_commit_compiles() {
    let publisher_where = face_where("W");
    face_compiles_with(
        "member_commit",
        &fixed_name_face("  signal commit : Level @10ms\n"),
        &format!(
            r#"
pub mod consumer {{
    use super::cabin::prelude::*;

    pub fn publisher<W>(port: W, level: super::Level)
    where
        W: {PUBLISHER_BOUNDS},
        {publisher_where},
    {{
        let mut publisher = super::cabin::Publisher::new(port);
        let _: ::core::result::Result<(), ::ridl_rt::port::WriteError> = publisher.commit(level);
        let () = Publish::commit(&mut publisher);
    }}
}}
"#
        ),
    );
}

/// A command named `nextEvent` is `next_event` on both clients: it meets
/// `Events::next_event`. `client.next_event(level)` is the member, and
/// `Events::next_event(&mut client)` the face's.
#[test]
fn a_member_named_next_event_compiles() {
    let client_where = face_where("P");
    face_compiles_with(
        "member_next_event",
        &fixed_name_face("  command nextEvent(level: Level) @[..50ms]\n"),
        &format!(
            r#"
pub mod consumer {{
    use super::cabin::prelude::*;

    pub fn client<P>(port: P, level: super::Level)
    where
        P: {CLIENT_BOUNDS},
        {client_where},
    {{
        let mut client = super::cabin::Client::new(port);
        let _: super::cabin::NextEventCall<'_, P> = client.next_event(level);
        let _: super::cabin::NextEvent<'_, P> = Events::next_event(&mut client);
    }}

    #[cfg(feature = "std")]
    pub fn blocking<P>(port: P, level: super::Level)
    where
        P: {CLIENT_BOUNDS},
        {client_where},
    {{
        let mut client = super::cabin::blocking::Client::new(port);
        let _: ::core::result::Result<(), ::ridl_rt::error::ClientError> = client.next_event(level);
        let _: ::core::result::Result<::core::option::Option<super::cabin::Event>, ::ridl_rt::port::ReadError> =
            Events::next_event(&mut client);
    }}
}}
"#
        ),
    );
}

/// A command named `withTimeout` is `with_timeout` on the blocking client: it
/// meets `Timeout::with_timeout`, the one fixed method that takes `self` by
/// value. On a blocking client held by value the dot call reaches the trait
/// method, because the probe's by-value step comes before its `&mut` step;
/// the consumer reaches the member through the inherent path
/// `blocking::Client::with_timeout(&mut client, level)`, and the dot call on
/// a `&mut` borrow of the client is the member again. On the async client,
/// which implements no `Timeout`, the dot call is the member.
#[test]
fn a_member_named_with_timeout_compiles() {
    let client_where = face_where("P");
    face_compiles_with(
        "member_with_timeout",
        &fixed_name_face("  command withTimeout(level: Level) @[..50ms]\n"),
        &format!(
            r#"
pub mod consumer {{
    use super::cabin::prelude::*;

    pub fn client<P>(port: P, level: super::Level)
    where
        P: {CLIENT_BOUNDS},
        {client_where},
    {{
        let mut client = super::cabin::Client::new(port);
        let _: super::cabin::WithTimeoutCall<'_, P> = client.with_timeout(level);
    }}

    #[cfg(feature = "std")]
    pub fn blocking<P>(port: P, level: super::Level)
    where
        P: {CLIENT_BOUNDS},
        {client_where},
    {{
        let client = super::cabin::blocking::Client::new(port);
        let mut client: super::cabin::blocking::Client<P> =
            client.with_timeout(::std::time::Duration::from_millis(10));
        let _: ::core::result::Result<(), ::ridl_rt::error::ClientError> =
            super::cabin::blocking::Client::with_timeout(&mut client, level);
        let borrowed: &mut super::cabin::blocking::Client<P> = &mut client;
        let _: ::core::result::Result<(), ::ridl_rt::error::ClientError> =
            borrowed.with_timeout(level);
    }}
}}
"#
        ),
    );
}

/// A signal named `withTimeout` is a read, `with_timeout(&self)`, on both
/// clients. On the blocking client the dot call on a client held by value is
/// `Timeout::with_timeout` as for the command, and the inherent path
/// `blocking::Client::with_timeout(&client)` is the member's one route: a
/// `&mut` borrow does not reach a `&self` member, because the probe meets the
/// by-value trait method at the dereferenced step before `&Client`. On the
/// async client the dot call is the member.
#[test]
fn a_signal_named_with_timeout_compiles() {
    let client_where = face_where("P");
    face_compiles_with(
        "signal_with_timeout",
        &fixed_name_face("  signal withTimeout : Level @10ms\n"),
        &format!(
            r#"
pub mod consumer {{
    use super::cabin::prelude::*;

    pub fn client<P>(port: P)
    where
        P: {CLIENT_BOUNDS},
        {client_where},
    {{
        let client = super::cabin::Client::new(port);
        let _: ::core::result::Result<::ridl_rt::sample::Sample<super::Level>, ::ridl_rt::port::ReadError> =
            client.with_timeout();
    }}

    #[cfg(feature = "std")]
    pub fn blocking<P>(port: P)
    where
        P: {CLIENT_BOUNDS},
        {client_where},
    {{
        let client = super::cabin::blocking::Client::new(port);
        let client: super::cabin::blocking::Client<P> =
            client.with_timeout(::std::time::Duration::from_millis(10));
        let _: ::core::result::Result<::ridl_rt::sample::Sample<super::Level>, ::ridl_rt::port::ReadError> =
            super::cabin::blocking::Client::with_timeout(&client);
    }}
}}
"#
        ),
    );
}

/// A command named `setTimeout` is `set_timeout` on the blocking client: it
/// meets `Timeout::set_timeout`. `client.set_timeout(level)` is the member,
/// and `Timeout::set_timeout(&mut client, None)` the face's.
#[test]
fn a_member_named_set_timeout_compiles() {
    let client_where = face_where("P");
    face_compiles_with(
        "member_set_timeout",
        &fixed_name_face("  command setTimeout(level: Level) @[..50ms]\n"),
        &format!(
            r#"
pub mod consumer {{
    #[cfg(feature = "std")]
    pub fn blocking<P>(port: P, level: super::Level)
    where
        P: {CLIENT_BOUNDS},
        {client_where},
    {{
        use super::cabin::prelude::*;
        let mut client = super::cabin::blocking::Client::new(port);
        let _: ::core::result::Result<(), ::ridl_rt::error::ClientError> = client.set_timeout(level);
        let () = Timeout::set_timeout(&mut client, None);
    }}
}}
"#
        ),
    );
}

/// A command named `subscribeWarning` beside the event `warning` is
/// `subscribe_warning` on both clients: it meets the generated
/// `Subscribe::subscribe_warning`. RIDL-149 does not refuse the pair, because
/// `subscribe_warning` and `warning` are distinct names.
/// `client.subscribe_warning(level)` is the member, and
/// `Subscribe::subscribe_warning(&mut client)` the face's.
#[test]
fn a_member_named_like_a_subscribe_method_compiles() {
    let client_where = face_where("P");
    face_compiles_with(
        "member_subscribe_warning",
        &fixed_name_face("  command subscribeWarning(level: Level) @[..50ms]\n"),
        &format!(
            r#"
pub mod consumer {{
    use super::cabin::prelude::*;

    pub fn client<P>(port: P, level: super::Level)
    where
        P: {CLIENT_BOUNDS},
        {client_where},
    {{
        let mut client = super::cabin::Client::new(port);
        let _: super::cabin::SubscribeWarningCall<'_, P> = client.subscribe_warning(level);
        let _: ::core::result::Result<(), ::ridl_rt::port::SubscribeError> =
            super::cabin::Subscribe::subscribe_warning(&mut client);
    }}

    #[cfg(feature = "std")]
    pub fn blocking<P>(port: P, level: super::Level)
    where
        P: {CLIENT_BOUNDS},
        {client_where},
    {{
        let mut client = super::cabin::blocking::Client::new(port);
        let _: ::core::result::Result<(), ::ridl_rt::error::ClientError> = client.subscribe_warning(level);
        let _: ::core::result::Result<(), ::ridl_rt::port::SubscribeError> =
            super::cabin::Subscribe::subscribe_warning(&mut client);
    }}
}}
"#
        ),
    );
}

/// A signal named `invalidateTemperature` beside the signal `temperature` is
/// `invalidate_temperature` on the publisher: it meets the generated
/// `Invalidate::invalidate_temperature`. `publisher.invalidate_temperature(level)`
/// is the member, and `Invalidate::invalidate_temperature(&mut publisher)` the
/// face's.
#[test]
fn a_member_named_like_an_invalidate_method_compiles() {
    let publisher_where = face_where("W");
    face_compiles_with(
        "member_invalidate_temperature",
        &fixed_name_face("  signal invalidateTemperature : Level @10ms\n"),
        &format!(
            r#"
pub mod consumer {{
    use super::cabin::prelude::*;

    pub fn publisher<W>(port: W, level: super::Level)
    where
        W: {PUBLISHER_BOUNDS},
        {publisher_where},
    {{
        let mut publisher = super::cabin::Publisher::new(port);
        let _: ::core::result::Result<(), ::ridl_rt::port::WriteError> =
            publisher.invalidate_temperature(level);
        let _: ::core::result::Result<(), ::ridl_rt::port::WriteError> =
            super::cabin::Invalidate::invalidate_temperature(&mut publisher);
    }}
}}
"#
        ),
    );
}

/// What a consumer writes: `use <iface>::prelude::*;` puts the fixed traits
/// and the per-interface traits in scope; two interfaces' preludes
/// glob-imported together do not conflict (each `Subscribe` and each
/// `Invalidate` is re-exported as `_`, and `Bind` re-exported by both is one
/// item); and every call site is the one an inherent method had. `Cabin` and
/// `Siren` each declare a signal and an event, so each prelude carries a
/// `Subscribe` and an `Invalidate` of its own, and the consumer dot-calls
/// both interfaces' `subscribe_<event>` and `invalidate_<signal>`: each
/// prelude is used, so neither is an unused import under `-D warnings`.
/// Interface `Names` declares a signal `new`, so `names::Client::new(port)` is
/// the member and the consumer binds the face through the qualified path
/// `<Client<_> as Bind>::new(port)` or the typed `let c: Client<_> =
/// Bind::new(port)` (ADR-0023 decision 7). The blocking half is under the
/// `std` cfg, as the module it uses is.
#[test]
fn a_consumer_of_two_preludes_compiles() {
    face_compiles_with(
        "preludes",
        r#"
package face.preludes

type Level : integer [0..100]
type Temperature : integer [-40..85]

struct Warning {
  code : Level
}

interface Cabin {
  signal  temperature : Temperature @10ms
  event   warning     : Warning @[100ms..1s]
  command setLevel(level: Level) @[..50ms]
}

interface Siren {
  signal level   : Level @10ms
  event  tripped : Warning @[100ms..1s]
}

interface Names {
  signal new : Level @10ms
  event  warning : Warning @[100ms..1s]
}
"#,
        r#"
pub mod consumer {
    use super::cabin::prelude::*;
    use super::siren::prelude::*;

    pub fn cabin<P>(port: P) -> Result<(), ::ridl_rt::port::SubscribeError>
    where
        P: ::ridl_rt::port::Encoded
            + ::ridl_rt::port::SignalReader
            + ::ridl_rt::port::EventSource
            + ::ridl_rt::port::Caller
            + ::ridl_rt::port::Clock
            + ::ridl_rt::port::Wakeable,
        super::Cabin: ::ridl_rt::contract::Sizes<P::Encoding>,
        super::Level: ::ridl_rt::payload::Payload<P::Encoding>,
        super::Temperature: ::ridl_rt::payload::Payload<P::Encoding>,
        super::Warning: ::ridl_rt::payload::Payload<P::Encoding>,
    {
        let mut client = super::cabin::Client::new(port);
        let _sample = client.temperature();
        client.subscribe_warning()?;
        let _next: super::cabin::NextEvent<'_, P> = client.next_event();
        Ok(())
    }

    pub fn siren<P>(port: P) -> Result<(), ::ridl_rt::port::SubscribeError>
    where
        P: ::ridl_rt::port::Encoded
            + ::ridl_rt::port::SignalReader
            + ::ridl_rt::port::EventSource
            + ::ridl_rt::port::Wakeable,
        super::Siren: ::ridl_rt::contract::Sizes<P::Encoding>,
        super::Level: ::ridl_rt::payload::Payload<P::Encoding>,
        super::Warning: ::ridl_rt::payload::Payload<P::Encoding>,
    {
        let mut client = super::siren::Client::new(port);
        let _sample = client.level();
        client.subscribe_tripped()?;
        let _next: super::siren::NextEvent<'_, P> = client.next_event();
        Ok(())
    }

    pub fn publish<W>(cabin: W, siren: W) -> Result<(), ::ridl_rt::port::WriteError>
    where
        W: ::ridl_rt::port::Encoded
            + ::ridl_rt::port::SignalWriter
            + ::ridl_rt::port::EventSink,
        super::Cabin: ::ridl_rt::contract::Sizes<W::Encoding>,
        super::Siren: ::ridl_rt::contract::Sizes<W::Encoding>,
        super::Level: ::ridl_rt::payload::Payload<W::Encoding>,
        super::Temperature: ::ridl_rt::payload::Payload<W::Encoding>,
        super::Warning: ::ridl_rt::payload::Payload<W::Encoding>,
    {
        let mut publisher = super::cabin::Publisher::new(cabin);
        publisher.invalidate_temperature()?;
        publisher.commit();
        let mut publisher = super::siren::Publisher::new(siren);
        publisher.invalidate_level()?;
        publisher.commit();
        Ok(())
    }

    #[cfg(feature = "std")]
    pub fn blocking<P>(port: P) -> Result<(), ::ridl_rt::port::SubscribeError>
    where
        P: ::ridl_rt::port::Encoded
            + ::ridl_rt::port::SignalReader
            + ::ridl_rt::port::EventSource
            + ::ridl_rt::port::Caller
            + ::ridl_rt::port::Clock
            + ::ridl_rt::port::Wakeable,
        super::Cabin: ::ridl_rt::contract::Sizes<P::Encoding>,
        super::Level: ::ridl_rt::payload::Payload<P::Encoding>,
        super::Temperature: ::ridl_rt::payload::Payload<P::Encoding>,
        super::Warning: ::ridl_rt::payload::Payload<P::Encoding>,
    {
        let mut client = super::cabin::blocking::Client::new(port)
            .with_timeout(::std::time::Duration::from_millis(10));
        client.set_timeout(None);
        client.subscribe_warning()?;
        let _event: Result<Option<super::cabin::Event>, ::ridl_rt::port::ReadError> =
            client.next_event();
        Ok(())
    }

    /// The qualified forms, on the interface whose member is named `new`.
    pub fn names<P>(port: P, other: P) -> Result<(), ::ridl_rt::port::ReadError>
    where
        P: ::ridl_rt::port::Encoded
            + ::ridl_rt::port::SignalReader
            + ::ridl_rt::port::EventSource
            + ::ridl_rt::port::Wakeable,
        super::Names: ::ridl_rt::contract::Sizes<P::Encoding>,
        super::Level: ::ridl_rt::payload::Payload<P::Encoding>,
        super::Warning: ::ridl_rt::payload::Payload<P::Encoding>,
    {
        use super::names::prelude::*;
        let client = <super::names::Client<P> as Bind>::new(port);
        let _sample = client.new()?;
        let typed: super::names::Client<P> = Bind::new(other);
        let _sample = typed.new()?;
        Ok(())
    }
}
"#,
    );
}

/// A prelude brings the `ridl_rt::face` traits its own interface's types
/// implement, and no other (ADR-0023 decision 7): `Horn` declares a signal
/// only, so `horn::prelude` re-exports `Bind`, `Publish` and `Invalidate` and
/// no `Timeout`, and `valve::blocking::Client`'s `with_timeout` is E0599
/// ("items from traits can only be used if the trait is in scope") with
/// `horn::prelude` alone in scope. With `valve::prelude` imported as well the
/// consumer compiles. The failing half is one `rustc` call with the `std`
/// cfg on, where the blocking module exists, whose failure is asserted; the
/// passing half is a `face_compiles_with` proof, with `valve::prelude`
/// imported inside the `std`-only function, because with the cfg off
/// `valve::prelude` adds nothing to what `horn::prelude` brings — `Bind`,
/// and `Timeout` only under `std` — and rustc reports it as an unused
/// import, which a third `rustc` call, with the cfg off and the import at
/// module level, pins as well.
#[test]
fn a_prelude_brings_only_its_own_interfaces_traits() {
    let source = r#"
package face.preludescope

type Level : integer [0..100]

interface Horn {
  signal active : Level @10ms
}

interface Valve {
  command open(level: Level) @[..50ms]
}
"#;
    let consumer = |module_preludes: &str, valve_preludes: &str| {
        format!(
            r#"
pub mod consumer {{
    {module_preludes}

    #[cfg(feature = "std")]
    pub fn valve<P>(port: P)
    where
        P: ::ridl_rt::port::Encoded
            + ::ridl_rt::port::Caller
            + ::ridl_rt::port::Clock
            + ::ridl_rt::port::Wakeable,
        super::Valve: ::ridl_rt::contract::Sizes<P::Encoding>,
        super::Level: ::ridl_rt::payload::Payload<P::Encoding>,
    {{
        {valve_preludes}
        let _client = super::valve::blocking::Client::new(port)
            .with_timeout(::std::time::Duration::from_millis(10));
    }}

    pub fn horn<W>(port: W)
    where
        W: ::ridl_rt::port::Encoded + ::ridl_rt::port::SignalWriter,
        super::Horn: ::ridl_rt::contract::Sizes<W::Encoding>,
        super::Level: ::ridl_rt::payload::Payload<W::Encoding>,
    {{
        let mut publisher = super::horn::Publisher::new(port);
        publisher.commit();
    }}
}}
"#
        )
    };

    let (face, compiled) = compile_face(
        "prelude_scope_horn_only",
        source,
        &consumer("use super::horn::prelude::*;", ""),
        true,
    );
    let stderr = String::from_utf8_lossy(&compiled.stderr);
    assert!(
        !compiled.status.success()
            && stderr.contains("error[E0599]")
            && stderr.contains("with_timeout"),
        "with_timeout must be E0599 under horn's prelude alone, rustc said:\n{stderr}\nsource:\n{face}"
    );

    face_compiles_with(
        "prelude_scope_both",
        source,
        &consumer(
            "use super::horn::prelude::*;",
            "use super::valve::prelude::*;",
        ),
    );

    let (face, compiled) = compile_face(
        "prelude_scope_unused",
        source,
        &consumer(
            "use super::horn::prelude::*;\n    use super::valve::prelude::*;",
            "",
        ),
        false,
    );
    let stderr = String::from_utf8_lossy(&compiled.stderr);
    assert!(
        !compiled.status.success() && stderr.contains("unused import: `super::valve::prelude::*`"),
        "valve's prelude must be an unused import with the std cfg off beside horn's, rustc said:\n{stderr}\nsource:\n{face}"
    );
}

/// `ridl_rt::face::Timeout` is under `ridl-rt`'s `std` feature (ADR-0021
/// decision 19), as the generated prelude's `#[cfg(feature = "std")]`
/// re-export of it assumes: a crate that names the trait compiles against a
/// `ridl-rt` built with `std` and fails to resolve the import (E0432) against
/// one built without. The proof is two bare `rustc` calls over a one-line
/// crate, the way the face proofs above are checked.
#[test]
fn timeout_is_under_ridl_rt_s_std_feature() {
    let dir = tempfile::tempdir().expect("a temp dir is created");
    let source_path = dir.path().join("names_timeout.rs");
    std::fs::write(&source_path, "pub use ridl_rt::face::Timeout;\n")
        .expect("the source is written");
    for std in [true, false] {
        let ridl_rt = if std {
            rustc::ridl_rt_rlib(dir.path())
        } else {
            rustc::ridl_rt_rlib_without_std(dir.path())
        };
        let compiled = std::process::Command::new("rustc")
            .args([
                "--edition",
                "2024",
                "--crate-type",
                "lib",
                "--emit=metadata",
            ])
            .arg("-o")
            .arg(dir.path().join(format!("libnames_timeout_std_{std}.rmeta")))
            .arg("--extern")
            .arg(format!("ridl_rt={}", ridl_rt.display()))
            .arg(&source_path)
            .output()
            .expect("rustc must be installed and runnable for this test to be meaningful");
        let stderr = String::from_utf8_lossy(&compiled.stderr);
        if std {
            assert!(
                compiled.status.success(),
                "`ridl_rt::face::Timeout` resolves with the std feature on, rustc said:\n{stderr}"
            );
        } else {
            assert!(
                !compiled.status.success() && stderr.contains("error[E0432]"),
                "`ridl_rt::face::Timeout` must not resolve with the std feature off, rustc said:\n{stderr}"
            );
        }
    }
}

/// Every top-level `impl` block of `source` — the descriptor impls (the
/// `Interface` impl, the buffer sizes, the per-member impls) and the codec
/// impls of the payload types — with the catalog hash bytes cut out and
/// returned on their own.
fn impl_blocks(source: &str) -> (Vec<String>, Vec<String>) {
    let mut blocks = Vec::new();
    let mut current: Option<String> = None;
    for line in source.lines() {
        if let Some(block) = current.as_mut() {
            block.push_str(line);
            block.push('\n');
            if line == "}" {
                blocks.push(current.take().expect("open block"));
            }
        } else if line.starts_with("impl") && line.ends_with('{') {
            current = Some(format!("{line}\n"));
        }
    }
    let mut hashes = Vec::new();
    let blocks = blocks
        .into_iter()
        .map(|block| match block.find("CatalogHash([") {
            Some(start) => {
                let end = start + block[start..].find("])").expect("hash end");
                hashes.push(block[start..end].split_whitespace().collect());
                format!("{}<hash>{}", &block[..start], &block[end..])
            }
            None => block,
        })
        .collect();
    (blocks, hashes)
}

/// A unit with one interface and the same unit with it made `internal`. Both
/// interfaces name only public types, so both are valid packages.
const ONE_MADE_INTERNAL: &str = r#"
package face.made_internal

type Level : integer [0..100]
struct Frame { level: Level }

interface Summary {
  signal level: Level @10ms
  command setLevel(level: Level) @[..50ms]
}

VISIBILITY interface Diagnostics {
  signal ticks: Level @10ms
  event frame: Frame @[100ms..1s]
  command reset(arg: Level) @[..50ms]
  query read(arg: Level): Frame @[..50ms]
}
"#;

/// Making one interface `internal` changes the catalog hash of the unit,
/// because visibility is part of what is hashed (ADR-0014 decision 15; the
/// reduced unit in `crates/ridl-ir/src/catalog_hash.rs` keeps each interface's
/// visibility), and so the `CATALOG` of every interface of the unit, the
/// public one beside it included. Only the interface made internal changes
/// its own hash, because no interface nests it. All other contents of the impl blocks stay equal.
#[test]
fn making_an_interface_internal_changes_only_the_catalog_hash_and_its_own_hash() {
    let emit = |visibility: &str| {
        let source = ONE_MADE_INTERNAL.replace("VISIBILITY ", visibility);
        let output = ridlc::compile("made_internal.ridl", &source);
        assert!(
            output
                .diagnostics
                .iter()
                .all(|d| d.severity != ridl_core::diag::Severity::Error),
            "the {visibility:?} source is a valid package: {:?}",
            output.diagnostics
        );
        generate_pipeline(&output.package, &[WireEncoding::FlatBuffers], false, &[])
            .expect("generate_pipeline")
            .rust_source
    };
    let internal_source = emit("internal ");
    let public_source = emit("");

    // The public sibling's own items do not change: its descriptor structs
    // stay `pub` with no `allow(dead_code)`, and its face module is the same.
    for descriptor in ["Summary", "SummaryLevel", "SummarySetLevel"] {
        for source in [&internal_source, &public_source] {
            let line = format!("pub struct {descriptor};");
            let at = source
                .lines()
                .position(|l| l == line)
                .unwrap_or_else(|| panic!("no `{line}` at the top level:\n{source}"));
            let previous = source.lines().nth(at - 1).expect("a line before");
            assert!(
                !previous.contains("allow(dead_code)"),
                "`{descriptor}` allows no dead code:\n{source}"
            );
        }
    }
    let face_module = |source: &str| {
        let start = source
            .find("\npub mod summary {\n")
            .unwrap_or_else(|| panic!("the public sibling's face:\n{source}"));
        let end = start + source[start..].find("\n}\n").expect("the module's end");
        source[start..end].to_string()
    };
    assert_eq!(
        face_module(&internal_source),
        face_module(&public_source),
        "the public sibling's face module does not change"
    );

    let (mut internal, internal_hashes) = impl_blocks(&internal_source);
    let (mut public, public_hashes) = impl_blocks(&public_source);

    assert_eq!(internal_hashes.len(), 2, "one CATALOG per interface");
    assert_eq!(public_hashes.len(), 2, "one CATALOG per interface");
    for hashes in [&internal_hashes, &public_hashes] {
        assert_eq!(hashes[0], hashes[1], "one hash per unit");
    }
    assert_ne!(
        internal_hashes[0], public_hashes[0],
        "visibility is hashed, so making an interface internal changes the hash"
    );
    // Leave Summary's hash in the comparison of the complete blocks.
    let take_diagnostics_hash = |blocks: &mut [String]| {
        let block = blocks
            .iter_mut()
            .find(|block| {
                block.starts_with("impl ::ridl_rt::contract::Interface for Diagnostics {")
            })
            .expect("Diagnostics descriptor");
        let start = block.find("InterfaceHash([").expect("interface hash");
        let end = start + block[start..].find("])").expect("hash end");
        block
            .drain(start..end)
            .filter(|c| !c.is_whitespace())
            .collect::<String>()
    };
    assert_ne!(
        take_diagnostics_hash(&mut internal),
        take_diagnostics_hash(&mut public)
    );
    assert_eq!(internal.len(), 27, "{internal:#?}");
    assert_eq!(internal, public, "every other impl block is equal");
}

/// A types-only package — one with an interface, built with an empty
/// `encodings` — compiles as a `no_std` crate against a `ridl-rt` built with
/// no feature at all: no encoding feature, and no `std`. That is the runtime
/// a consumer links when the generated `Cargo.toml` enables no encoding
/// feature and the consumer turns the defaults off, so a codec item or a face
/// item left in a types-only package fails here, where
/// `::ridl_rt::flatbuffers` and `::ridl_rt::task` do not exist. The crate root
/// is the one `ridl build` writes: `no_std`, with `alloc` linked under the
/// name `std` for the `::std::string::String` a string type names.
#[test]
fn a_types_only_crate_compiles_without_a_codec() {
    let output = ridlc::compile(
        "types_only.ridl",
        "package probe.typesonly

type Level : integer [0..100]
type Label : string [0..8]

struct Reading {
  level : Level
  label : Label
}

interface Cabin {
  signal level : Level @10ms
  signal reading : Reading @10ms
}
",
    );
    let errors: Vec<_> = output
        .diagnostics
        .iter()
        .filter(|diagnostic| matches!(diagnostic.severity, ridl_core::diag::Severity::Error))
        .collect();
    assert!(
        errors.is_empty(),
        "types_only.ridl must compile with no error, got: {errors:?}"
    );
    let source = generate_face_with(&output.package, &[])
        .expect("generate_face_with")
        .rust_source;
    // Anti-vacuity: the proof is about a package that would carry a codec and
    // a face if the list named one, so both must be absent and the types
    // present, or the compile below proves nothing about the boundary.
    assert!(
        source.contains("pub struct Reading {") && source.contains("::std::string::String"),
        "the domain types are emitted, got:\n{source}"
    );
    for marker in ["Payload<", "FbView", "ridl_rt::contract", "pub mod cabin"] {
        assert!(
            !source.contains(marker),
            "a types-only package must not contain `{marker}`, got:\n{source}"
        );
    }

    let dir = tempfile::tempdir().expect("a temp dir is created");
    let source_path = dir.path().join("types_only.rs");
    std::fs::write(
        &source_path,
        format!("#![no_std]\nextern crate alloc as std;\n{source}"),
    )
    .expect("the generated source is written");
    let ridl_rt = rustc::ridl_rt_rlib_bare(dir.path());
    let compiled = std::process::Command::new("rustc")
        .args([
            "--edition",
            "2024",
            "--crate-type",
            "lib",
            "--emit=metadata",
            "-D",
            "warnings",
        ])
        .arg("-o")
        .arg(dir.path().join("libtypes_only.rmeta"))
        .arg("--extern")
        .arg(format!("ridl_rt={}", ridl_rt.display()))
        .arg(&source_path)
        .output()
        .expect("rustc must be installed and runnable for this test to be meaningful");
    assert!(
        compiled.status.success(),
        "a types-only package must compile as no_std against a bare ridl-rt, rustc said:\n{}\nsource:\n{source}",
        String::from_utf8_lossy(&compiled.stderr)
    );
}

/// The `Event` enum derives each trait its payloads allow, independently
/// (driftsys/ridl#486), so a derive the payload cannot support is a compile
/// error in the generated crate. This proves the four shapes compile and
/// that each derived trait is really there: `Reading` is `Copy` and `Eq`,
/// `Note` is `Eq` and not `Copy`, `Drift` is `Copy` and not `Eq`, and `Mixed`
/// is neither. The consumer asserts each trait through a bound, so a missing
/// derive fails the build and a derive the payload refuses fails it too.
#[test]
fn each_event_enum_compiles_with_the_derives_its_payloads_allow() {
    face_compiles_with(
        "derives",
        r#"
package face.derives

type Level : integer [0..100]
type Tag : string [1..16]
type Ratio : float [0.0..1.0]

struct Reading {
  level : Level
}

struct Note {
  tag : Tag
}

struct Drift {
  ratio : Ratio
}

struct Mixed {
  tag : Tag
  ratio : Ratio
}

interface Plain {
  event changed : Reading @[100ms..1s]
}

interface Noted {
  event logged : Note @[100ms..1s]
}

interface Drifted {
  event measured : Drift @[100ms..1s]
}

interface Blended {
  event blended : Mixed @[100ms..1s]
}
"#,
        r#"
pub mod consumer {
    fn debug<T: ::core::fmt::Debug>() {}
    fn clone<T: ::core::clone::Clone>() {}
    fn copy<T: ::core::marker::Copy>() {}
    fn partial_eq<T: ::core::cmp::PartialEq>() {}
    fn eq<T: ::core::cmp::Eq>() {}

    pub fn derives() {
        debug::<super::plain::Event>();
        clone::<super::plain::Event>();
        copy::<super::plain::Event>();
        partial_eq::<super::plain::Event>();
        eq::<super::plain::Event>();

        debug::<super::noted::Event>();
        clone::<super::noted::Event>();
        partial_eq::<super::noted::Event>();
        eq::<super::noted::Event>();

        debug::<super::drifted::Event>();
        clone::<super::drifted::Event>();
        copy::<super::drifted::Event>();
        partial_eq::<super::drifted::Event>();

        debug::<super::blended::Event>();
        clone::<super::blended::Event>();
        partial_eq::<super::blended::Event>();
    }
}
"#,
    );
}

#[test]
fn byte_and_text_upload_queries_compile_with_plain_and_distinct_streamed_replies() {
    face_compiles(
        "raw_upload_queries",
        r#"
package face.raw_upload_queries
type Level : integer [0..100]
interface Transform {
 query sum(limit: Level, data: <bytes>): Level @[..100ms] [
 ensure result <= 100
]
 query pipe(data: <string>): <Level> @[..1s]
}
"#,
    );
}

// ---------------------------------------------------------------------------
// Nested interface members
// ---------------------------------------------------------------------------

/// Emits the face of `source` as the root of a library crate, so every face
/// module is public, and checks it with `clippy-driver` and `-D warnings`,
/// with the `std` cfg on and off, in editions 2021 and 2024. A generated crate
/// is linted the same way by `just demo`; a lint the emitter draws fails here.
fn face_lints_clean(name: &str, source: &str) {
    for edition in ["2021", "2024"] {
        for std in [true, false] {
            let (face, compiled) = compile_face_with_driver(
                "clippy-driver",
                edition,
                name,
                source,
                "",
                std,
                &[WireEncoding::FlatBuffers],
                &[],
            );
            assert!(
                compiled.status.success(),
                "the emitted face must lint clean as edition {edition} with the std cfg {}, clippy said:\n{}\nsource:\n{face}",
                if std { "on" } else { "off" },
                String::from_utf8_lossy(&compiled.stderr)
            );
        }
    }
}

/// The nested-member fixture as a public library: the public `Client` impls
/// of the outer face name no private trait in their bounds (`private_bounds`).
#[test]
fn a_nested_member_face_is_a_public_library_that_lints_clean() {
    let source = std::fs::read_to_string(
        std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/nested_face.ridl"),
    )
    .expect("the fixture is read");
    face_lints_clean("nested_public", &source);
}

/// An outer interface with no event of its own and a nested member with an
/// event: the event read takes the outer number and routes no occurrence of
/// its own under it.
#[test]
fn a_nested_event_with_no_outer_event_lints_clean() {
    face_lints_clean(
        "nested_events_only",
        r#"
package face.nested.raised

/// A level.
type Level : integer [0..100]

/// One widget.
interface Widget {
  /// The widget moved.
  event moved : Level @[100ms..1s]
}

/// A screen.
interface Screen {
  /// The screen's brightness.
  signal brightness : Level @10ms
  /// The widgets.
  slots : [Widget; 2]
}
"#,
    );
}

/// A nested interface with a command alone, under an outer interface with no
/// waiting member of its own: the outer blocking module holds the accessor
/// and no deadline helper it would not call.
#[test]
fn a_command_only_nested_member_lints_clean() {
    face_lints_clean(
        "nested_command_only",
        r#"
package face.nested.calls

/// A level.
type Level : integer [0..100]

/// One widget.
interface Widget {
  /// Sets the level.
  command setLevel(level: Level) @[..50ms]
}

/// A screen.
interface Screen {
  /// The widget.
  slot : Widget
}
"#,
    );
}

/// An indexed nested member whose interface has a signal alone, under an
/// outer interface with an event: the blocking accessor returns the async
/// view as it is.
#[test]
fn a_signal_only_indexed_member_lints_clean() {
    face_lints_clean(
        "nested_signal_only",
        r#"
package face.nested.reads

/// A level.
type Level : integer [0..100]

/// One widget.
interface Widget {
  /// The widget's level.
  signal level : Level @10ms
}

/// A screen.
interface Screen {
  /// The screen dimmed.
  event dimmed : Level @[100ms..1s]
  /// The widgets.
  slots : [Widget; 5]
}
"#,
    );
}

/// An outer interface that nests an interface the pipeline skips refuses the
/// package, with an error that names the nested member and the nested
/// interface, both through `generate_pipeline` and through the backend
/// contract, which reaches the pipeline with the model alone: the outer
/// descriptors and face would name the skipped interface's items, which the
/// output does not hold. Without the nesting member the package is generated,
/// the interface is skipped with its note, and the output compiles.
#[test]
fn an_outer_interface_that_nests_a_skipped_interface_is_refused() {
    use ridl_ir::codegen::Backend as _;

    let skipped = r#"
package face.nested.skipped

/// A rate.
type Rate : float

/// An interface the pipeline skips: its clause has no exact binary64 value.
interface Bounds {
  /// Sets the rate.
  command set(rate: Rate) @[..1s] [require rate == 0.1]
}

/// A screen with nothing skipped.
interface Other {
  /// The other rate.
  signal rate : Rate @10ms
}
"#;
    let nesting = format!(
        "{skipped}
/// A screen that nests the skipped interface.
interface Screen {{
  /// The screen's rate.
  signal rate : Rate @10ms
  /// The bounds.
  bounds : Bounds
}}
"
    );
    let compile = |source: &str| {
        let output = ridlc::compile("nested_skipped.ridl", source);
        let errors: Vec<_> = output
            .diagnostics
            .iter()
            .filter(|diagnostic| matches!(diagnostic.severity, ridl_core::diag::Severity::Error))
            .collect();
        assert!(errors.is_empty(), "{errors:?}");
        output.package
    };
    let package = compile(&nesting);
    let error = match generate_pipeline(&package, &[WireEncoding::FlatBuffers], false, &[]) {
        Ok(generated) => panic!("the package must be refused:\n{}", generated.rust_source),
        Err(error) => error.message,
    };
    assert!(
        error
            .contains("nested member `Screen.bounds` names interface `face.nested.skipped.Bounds`"),
        "the error names the member and the nested interface: {error}"
    );
    assert!(error.contains("rate == 0.1"), "and the reason: {error}");
    let request = ridl_ir::codegen::v1::CodegenRequest {
        model: Some(ridl_ir::codegen::lower(&package, &[])),
        options: vec![ridl_ir::codegen::v1::BackendOption {
            key: "encodings".to_string(),
            value: "flatbuffers".to_string(),
        }],
        artifact_base: "nested_skipped".to_string(),
        ..Default::default()
    };
    let response = ridl_backend_rust::Backend.generate(&request);
    assert!(response.files.is_empty(), "the backend writes no file");
    let messages: Vec<String> = response
        .diagnostics
        .into_iter()
        .map(|diagnostic| diagnostic.message)
        .collect();
    assert!(
        messages.iter().any(|message| message.contains(
            "nested member `Screen.bounds` names interface `face.nested.skipped.Bounds`"
        )),
        "the backend contract refuses the package: {messages:?}"
    );

    let generated = generate_pipeline(&compile(skipped), &[WireEncoding::FlatBuffers], false, &[])
        .expect("the pipeline skips the interface rather than refusing the package")
        .rust_source;
    assert!(generated.contains("const __RIDL_NO_FACE_Bounds: () = ();"));
    assert!(generated.contains("pub mod other {"), "{generated}");

    let dir = tempfile::tempdir().expect("a temp dir is created");
    let source_path = dir.path().join("nested_skipped.rs");
    std::fs::write(&source_path, &generated).expect("the generated source is written");
    let ridl_rt = rustc::ridl_rt_rlib(dir.path());
    let compiled = std::process::Command::new("rustc")
        .args([
            "--edition",
            "2024",
            "--crate-type",
            "lib",
            "--emit=metadata",
        ])
        .arg("--cfg")
        .arg(r#"feature="std""#)
        .arg("-o")
        .arg(dir.path().join("libnested_skipped.rmeta"))
        .arg("--extern")
        .arg(format!("ridl_rt={}", ridl_rt.display()))
        .arg(&source_path)
        .output()
        .expect("rustc must be installed and runnable for this test to be meaningful");
    assert!(
        compiled.status.success(),
        "the pipeline output must compile, rustc said:\n{}",
        String::from_utf8_lossy(&compiled.stderr)
    );
}

/// A nested member whose interface has a stream member or an upload is
/// generated, for the pipeline and for `generate_face_with`, and the face
/// lints clean with the `std` cfg on and off: the outer `Streams` holds the
/// `Streams` of each instance, an indexed one and a named one, and the outer
/// face has no call of its own.
#[test]
fn a_nested_interface_with_a_stream_member_lints_clean() {
    let source = r#"
package face.nested.streamed

/// A level.
type Level : integer [0..100]

/// One widget with a streamed reply and an upload.
interface Widget {
  /// The widget's level.
  signal level : Level @10ms
  /// Feeds levels.
  query feed(n: Level): <Level> @[..1s]
  /// Stores bytes.
  command put(data: <bytes>) @[..1s]
}

/// A screen.
interface Screen {
  /// The widgets.
  slots : [Widget; 2]
  /// The named widget.
  other : Widget
}
"#;
    let output = ridlc::compile("nested_streamed.ridl", source);
    for generated in [
        generate_pipeline(&output.package, &[WireEncoding::FlatBuffers], false, &[]),
        generate_face_with(&output.package, &[WireEncoding::FlatBuffers]),
    ] {
        let generated = generated.unwrap_or_else(|error| panic!("generate: {}", error.message));
        assert!(
            generated.rust_source.contains(">>::streams_claim::<"),
            "the outer face claims through the nested `Streams`:\n{}",
            generated.rust_source
        );
    }
    face_lints_clean("nested_streamed", source);
}

/// An outer interface with its own stream, its own upload and a nested
/// interface with streams: the outer `Streams` holds its own slots next to the
/// nested ones, and the face lints clean.
#[test]
fn an_outer_with_own_and_nested_streams_lints_clean() {
    face_lints_clean(
        "nested_own_and_nested_streams",
        r#"
package face.nested.both

/// A level.
type Level : integer [0..100]

/// One widget.
interface Widget {
  /// Feeds levels.
  query feed(n: Level): <Level> @[..1s]
  /// Stores bytes.
  query store(n: Level, data: <bytes>): Level @[..1s]
}

/// A screen with a stream of its own.
interface Screen {
  /// Feeds text.
  query note(n: Level): <string> @[..1s]
  /// Sets the brightness.
  command setBrightness(level: Level) @[..50ms]
  /// The widgets.
  slots : [Widget; 3]
}
"#,
    );
}

/// An inline service body nests a streaming interface: its Rust face is
/// generated from the same steps as an interface's, with the `Streams` of the
/// instance in the service's own, and lints clean.
#[test]
fn an_inline_service_that_nests_a_streaming_interface_lints_clean() {
    face_lints_clean(
        "nested_service_streams",
        r#"
package face.nested.doors

/// A level.
type Level : integer [0..100]

/// One widget with a stream and an upload.
interface Widget {
  /// Feeds levels.
  query feed(n: Level): <Level> @[..1s]
  /// Stores bytes.
  command put(data: <bytes>) @[..1s]
}

/// The doors, with one widget for the left door and two for the right.
service Doors {
  /// The left door's widget.
  left : Widget
  /// The right door's widgets.
  right : [Widget; 2]
}
"#,
    );
}

/// The nested-stream fixture as a public library.
#[test]
fn the_nested_stream_fixture_lints_clean() {
    let source = std::fs::read_to_string(
        std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/nested_streams.ridl"),
    )
    .expect("the fixture is read");
    face_lints_clean("nested_streams_public", &source);
}

/// An outer interface with calls of its own and nested members whose
/// interfaces have calls, an indexed one with a query alone and a named one
/// with a command and an event: `serve` and `dispatch` route the outer's own
/// number and each instance's, and the provider, the publisher views and the
/// blocking `serve` lint clean.
#[test]
fn an_outer_with_own_and_nested_calls_lints_clean() {
    face_lints_clean(
        "nested_own_and_nested_calls",
        r#"
package face.nested.mixed

/// A level.
type Level : integer [0..100]

/// A reader.
interface Reader {
  /// Reads a level.
  query read(at: Level): Level @[..200ms]
}

/// A widget.
interface Widget {
  /// Sets the level.
  command setLevel(level: Level) @[..50ms]
  /// The widget moved.
  event moved : Level @[100ms..1s]
}

/// A screen.
interface Screen {
  /// Sets the brightness.
  command setBrightness(level: Level) @[..50ms]
  /// Reads the brightness.
  query brightness(at: Level): Level @[..200ms]
  /// The readers.
  readers : [Reader; 3]
  /// The widget.
  widget : Widget
}
"#,
    );
}

/// An outer interface with no signal and no event of its own, whose nested
/// interface has a signal and an event: the publisher hands out views only,
/// and the outer has no call, so it gets no provider.
#[test]
fn a_publisher_of_views_only_lints_clean() {
    face_lints_clean(
        "nested_views_only",
        r#"
package face.nested.views

/// A level.
type Level : integer [0..100]

/// A widget.
interface Widget {
  /// The widget's level.
  signal level : Level @10ms
  /// The widget moved.
  event moved : Level @[100ms..1s]
}

/// A screen.
interface Screen {
  /// The widgets.
  slots : [Widget; 2]
}
"#,
    );
}

/// A nested member whose interface is declared in another package of the
/// build: the outer face names the nested module and descriptor through
/// their `crate::` paths, and the two packages, placed in the module tree
/// `ridlc` writes, lint clean as a public library.
#[test]
fn a_nested_member_of_another_package_compiles() {
    let fixture = |file: &str| {
        let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("tests/fixtures")
            .join(file);
        std::fs::read_to_string(&path)
            .unwrap_or_else(|error| panic!("read {}: {error}", path.display()))
    };
    let (parts_source, holder_source) = nested_unit(
        &fixture("nested_parts.ridl"),
        &fixture("nested_holder.ridl"),
    );
    assert!(
        holder_source.contains("crate::face::parts::widget::Client"),
        "the accessor names the nested module of the other package:\n{holder_source}"
    );
    assert!(
        holder_source.contains("pub const SLOTS"),
        "the outer client has the accessor:\n{holder_source}"
    );
    lint_two_packages("nested_cross", &parts_source, &holder_source);
}

/// The two packages of one unit, placed in the module tree `ridlc` writes
/// (`face::parts` and `face::holder`), linted as a public library of edition
/// 2024 and, to check the generated code against the edition `ridl-rt` is
/// written in, of edition 2021, with `-D warnings`.
fn lint_two_packages(name: &str, parts_source: &str, holder_source: &str) {
    let crate_source = format!(
        "pub mod face {{\npub mod parts {{\n{parts_source}\n}}\npub mod holder {{\n{holder_source}\n}}\n}}\n"
    );
    for edition in ["2021", "2024"] {
        let dir = tempfile::tempdir().expect("a temp dir is created");
        let source_path = dir.path().join(format!("{name}.rs"));
        std::fs::write(&source_path, &crate_source).expect("the generated source is written");
        let ridl_rt = rustc::ridl_rt_rlib(dir.path());
        let compiled = std::process::Command::new("clippy-driver")
            .args([
                "--edition",
                edition,
                "--crate-type",
                "lib",
                "--emit=metadata",
                "-D",
                "warnings",
            ])
            .arg("--cfg")
            .arg(r#"feature="std""#)
            .arg("-o")
            .arg(dir.path().join(format!("lib{name}.rmeta")))
            .arg("--extern")
            .arg(format!("ridl_rt={}", ridl_rt.display()))
            .arg(&source_path)
            .output()
            .expect("clippy-driver must be installed and runnable for this test to be meaningful");
        assert!(
            compiled.status.success(),
            "the two packages must lint clean as edition {edition}, clippy said:\n{}",
            String::from_utf8_lossy(&compiled.stderr)
        );
    }
}

/// A nested member whose interface, with a stream member and an upload, is
/// declared in another package of the build: the outer `Streams` names the
/// nested `Streams` through the nested module's `__RidlFace`, which holds the
/// payload bounds the outer face cannot restate, and the two packages lint
/// clean.
#[test]
fn a_nested_interface_of_another_package_streams() {
    let parts = r#"
package face.parts

/// A level.
type Level : integer [0..100]

/// One widget with a stream, a byte upload and a command.
interface Widget {
  /// Feeds levels.
  query feed(n: Level): <Level> @[..1s]
  /// Stores bytes.
  command put(data: <bytes>) @[..1s]
  /// Sets the level.
  command setLevel(level: Level) @[..50ms]
}
"#;
    let holder = r#"
package face.holder

import face.parts.Widget

/// A screen with an indexed and a named widget of another package.
interface Screen {
  /// The two widgets.
  slots : [Widget; 2]
  /// The named widget.
  other : Widget
}
"#;
    let (parts_source, holder_source) = nested_unit(parts, holder);
    assert!(
        holder_source.contains("crate::face::parts::widget::__ridl_face::__RidlFace"),
        "the outer `Streams` names the nested interface's `Streams` through its path:\n{holder_source}"
    );
    lint_two_packages("nested_stream_cross", &parts_source, &holder_source);
}

/// The source of a nested interface whose stream queries the face carries no
/// item for: `Raw` holds such a query alone, `Mixed` holds three of them beside
/// one member of each kind the face carries. `Outer` nests both.
const NESTED_UNCARRIED: &str = r#"
package face.parts

/// A level.
type Level : integer [0..100]

/// One query the face carries no item for.
interface Raw {
  /// Echoes bytes.
  query echo(x: <bytes>): <bytes> @[..1s]
}

/// Queries the face carries no item for, beside members it carries.
interface Mixed {
  /// Echoes bytes.
  query echo(x: <bytes>): <bytes> @[..1s]
  /// Turns levels into bytes.
  query pack(x: <Level>): <bytes> @[..1s]
  /// Echoes text.
  query say(x: <string>): <string> @[..1s]
  /// The level.
  signal level : Level @10ms
  /// The level moved.
  event moved : Level @[100ms..1s]
  /// Sets the level.
  command setLevel(level: Level) @[..50ms]
  /// Reads a level.
  query read(at: Level): Level @[..200ms]
}

/// One query with two streams the face carries.
interface Duplex {
  /// Turns bytes into levels.
  query tail(x: <bytes>): <Level> @[..1s]
}

/// Nests all three.
interface Outer {
  /// The raw member.
  bar : Raw
  /// The mixed members.
  mixed : [Mixed; 2]
  /// The duplex member.
  duplex : Duplex
}
"#;

/// A nested member gets what the face of its interface carries and nothing
/// else: a query from bytes to bytes has no item in the face of its interface,
/// so a holder names no module, no `Provider` and no `Streams` for it.
#[test]
fn a_nested_bytes_to_bytes_query_compiles() {
    let source = NESTED_UNCARRIED.replace("package face.parts", "package face.uncarried");
    face_compiles("nested_uncarried", &source);
    let generated = generate_pipeline(
        &ridlc::compile("nested_uncarried.ridl", &source).package,
        &[WireEncoding::FlatBuffers],
        false,
        &[],
    )
    .unwrap_or_else(|error| panic!("generate: {}", error.message));
    assert_carried_members(&generated.rust_source);
}

/// The holder of [`NESTED_UNCARRIED`] has no accessor for `Raw`, has one for
/// `Duplex`, whose only member has two streams the face carries, and registers
/// of each `Mixed` instance the two calls the face carries.
fn assert_carried_members(holder: &str) {
    let compact: String = holder.chars().filter(|c| !c.is_whitespace()).collect();
    assert!(!compact.contains("pubfnbar("), "{holder}");
    assert!(compact.contains("pubfnduplex("), "{holder}");
    assert!(
        compact.contains(
            "NESTED[2].number,&[::ridl_rt::contract::Ordinal(6u32),::ridl_rt::contract::Ordinal(7u32)"
        ),
        "{holder}"
    );
}

/// The same holds when another package of the unit declares the nested
/// interface, where the holder's model has only the facts of
/// `NestedTarget.members`.
#[test]
fn a_nested_bytes_to_bytes_query_of_another_package_compiles() {
    let (parts, holder) = NESTED_UNCARRIED
        .split_once("/// Nests all three.")
        .expect("the source holds the holder");
    let holder = format!(
        "package face.holder\n\nimport face.parts.Raw\nimport face.parts.Mixed\nimport face.parts.Duplex\n\n/// Nests all three.{holder}"
    );
    let (parts_source, holder_source) = nested_unit(parts, &holder);
    assert_carried_members(&holder_source);
    lint_two_packages("nested_uncarried_cross", &parts_source, &holder_source);
}

/// Generates the two packages of one unit, `face`, whose directory tree holds
/// `face.parts` (from `parts`) and `face.holder` (from `holder`): a nested
/// member names an interface of its own unit only (RIDL-166). Returns the
/// Rust source of each package, generated with FlatBuffers and with the other
/// package handed in.
fn nested_unit(parts: &str, holder: &str) -> (String, String) {
    let source =
        |generated: Result<ridl_backend_rust::Generated, ridl_backend_rust::GenerateError>| {
            generated
                .unwrap_or_else(|error| panic!("generate: {}", error.message))
                .rust_source
        };
    let (parts, holder) = nested_unit_results(parts, holder);
    (source(parts), source(holder))
}

/// [`nested_unit`]'s two `generate_pipeline` results, as they are.
fn nested_unit_results(
    parts: &str,
    holder: &str,
) -> (
    Result<ridl_backend_rust::Generated, ridl_backend_rust::GenerateError>,
    Result<ridl_backend_rust::Generated, ridl_backend_rust::GenerateError>,
) {
    let unit = tempfile::tempdir().expect("a temp dir is created");
    std::fs::write(
        unit.path().join("ridl.toml"),
        "[package]\nname = \"face\"\nversion = \"1.0.0\"\n",
    )
    .expect("the manifest is written");
    for (directory, file, text) in [
        ("parts", "nested_parts.ridl", parts),
        ("holder", "nested_holder.ridl", holder),
    ] {
        let target = unit.path().join(directory);
        std::fs::create_dir(&target).expect("the package directory is created");
        std::fs::write(target.join(file), text).expect("the source is written");
    }
    let packages = podbuf::compile_workspace(unit.path()).unwrap_or_else(|error| panic!("{error}"));
    let find = |name: &str| {
        packages
            .iter()
            .find(|package| package.name == name)
            .unwrap_or_else(|| panic!("the {name} package"))
    };
    let (parts, holder) = (find("face.parts"), find("face.holder"));
    let emit = |package, others: &[&ridl_ir::v2::Package]| {
        generate_pipeline(package, &[WireEncoding::FlatBuffers], false, others)
    };
    (emit(parts, &[holder]), emit(holder, &[parts]))
}

/// An outer interface whose nested target, in another package of the same
/// unit, is skipped by the emitter refuses its own package, with an error
/// that names the nested member and the nested interface, so no output that
/// names the skipped interface's items is returned. The package that declares
/// the skipped interface is still generated, with its note, and compiles.
#[test]
fn an_outer_interface_that_nests_a_skipped_interface_of_another_package_is_refused() {
    let parts = r#"
package face.parts

/// A level.
type Level : integer [0..100]

/// A rate.
type Rate : float

/// One widget the pipeline skips: its clause has no exact binary64 value.
interface Widget {
  /// The widget's level.
  signal level : Level @10ms
  /// Sets the widget's rate.
  command setRate(rate: Rate) @[..50ms] [require rate == 0.1]
}
"#;
    let holder = r#"
package face.holder

import face.parts.Widget
import face.parts.Level

/// A screen with two indexed widgets of another package.
interface Screen {
  /// The screen's brightness.
  signal brightness : Level @10ms
  /// The two widgets.
  slots : [Widget; 2]
}
"#;
    let (parts_generated, holder_generated) = nested_unit_results(parts, holder);
    let error = match holder_generated {
        Ok(generated) => panic!(
            "the outer package must be refused:\n{}",
            generated.rust_source
        ),
        Err(error) => error.message,
    };
    assert!(
        error.contains("nested member `Screen.slots` names interface `face.parts.Widget`"),
        "the error names the member and the nested interface: {error}"
    );
    assert!(
        error.contains("rate == 0.1"),
        "the error gives the reason: {error}"
    );
    let parts_source = parts_generated
        .unwrap_or_else(|error| panic!("generate: {}", error.message))
        .rust_source;
    assert!(parts_source.contains("const __RIDL_NO_FACE_Widget: () = ();"));
    let crate_source = format!("pub mod face {{\npub mod parts {{\n{parts_source}\n}}\n}}\n");
    let dir = tempfile::tempdir().expect("a temp dir is created");
    let source_path = dir.path().join("nested_cross_skipped.rs");
    std::fs::write(&source_path, &crate_source).expect("the generated source is written");
    let ridl_rt = rustc::ridl_rt_rlib(dir.path());
    let compiled = std::process::Command::new("rustc")
        .args([
            "--edition",
            "2024",
            "--crate-type",
            "lib",
            "--emit=metadata",
        ])
        .arg("--cfg")
        .arg(r#"feature="std""#)
        .arg("-o")
        .arg(dir.path().join("libnested_cross_skipped.rmeta"))
        .arg("--extern")
        .arg(format!("ridl_rt={}", ridl_rt.display()))
        .arg(&source_path)
        .output()
        .expect("rustc must be runnable");
    assert!(
        compiled.status.success(),
        "the package of the skipped interface must compile, rustc said:\n{}",
        String::from_utf8_lossy(&compiled.stderr)
    );
}

/// The backend contract over a model built from `source`, after `edit` ran
/// on it: the generated file's text, or the diagnostics when no file is
/// written. A panic of the backend fails the test with its own message.
fn contract_over(
    source: &str,
    edit: impl FnOnce(&mut ridl_ir::codegen::v1::Model),
) -> Result<String, Vec<String>> {
    use ridl_ir::codegen::Backend as _;

    let output = ridlc::compile("contract_over.ridl", source);
    let mut model = ridl_ir::codegen::lower(&output.package, &[]);
    edit(&mut model);
    let request = ridl_ir::codegen::v1::CodegenRequest {
        model: Some(model),
        options: vec![ridl_ir::codegen::v1::BackendOption {
            key: "encodings".to_string(),
            value: "flatbuffers".to_string(),
        }],
        artifact_base: "contract_over".to_string(),
        ..Default::default()
    };
    let response = std::panic::catch_unwind(|| ridl_backend_rust::Backend.generate(&request));
    let response = match response {
        Ok(response) => response,
        Err(_) => panic!("the backend panicked instead of answering"),
    };
    let text = response.files.iter().find_map(|file| match &file.content {
        Some(ridl_ir::codegen::v1::generated_file::Content::Text(text)) => Some(text.clone()),
        _ => None,
    });
    text.ok_or_else(|| {
        response
            .diagnostics
            .into_iter()
            .map(|diagnostic| diagnostic.message)
            .collect()
    })
}

/// A model handed to the backend contract whose nested member lists fewer
/// instances than its count (none, here, for a member whose interface has a
/// call, inside an outer interface with no call of its own) is refused with
/// an error that names the member; the backend does not panic.
#[test]
fn a_nested_member_without_its_instances_is_refused_by_the_contract() {
    let source = r#"
package face.nested.empty

/// A level.
type Level : integer [0..100]

/// A widget.
interface Widget {
  /// Sets the level.
  command setLevel(level: Level) @[..50ms]
}

/// A screen with no call of its own.
interface Screen {
  /// The widgets.
  slots : [Widget; 2]
}
"#;
    contract_over(source, |_| {}).expect("the model as lowered is generated");
    let messages = contract_over(source, |model| {
        for interface in &mut model.interfaces {
            for slot in &mut interface.slots {
                if let Some(ridl_ir::codegen::v1::interaction_slot::Occupant::Nested(nested)) =
                    slot.occupant.as_mut()
                {
                    nested.instances.clear();
                }
            }
        }
    })
    .expect_err("the model is refused");
    assert!(
        messages
            .iter()
            .any(|message| message.contains("nested member `Screen.slots`")
                && message.contains("instance")),
        "{messages:?}"
    );
}

/// A model whose nested member lists more instances than its count (three
/// for `[Widget; 2]`) is refused as one with too few is: an extra instance
/// has no index an accessor, `serve` or `dispatch` could address it by.
#[test]
fn a_nested_member_with_an_extra_instance_is_refused_by_the_contract() {
    let source = r#"
package face.nested.extra

/// A level.
type Level : integer [0..100]

/// A widget.
interface Widget {
  /// Sets the level.
  command setLevel(level: Level) @[..50ms]
}

/// A screen with no call of its own.
interface Screen {
  /// The widgets.
  slots : [Widget; 2]
}
"#;
    let messages = contract_over(source, |model| {
        for interface in &mut model.interfaces {
            for slot in &mut interface.slots {
                if let Some(ridl_ir::codegen::v1::interaction_slot::Occupant::Nested(nested)) =
                    slot.occupant.as_mut()
                {
                    let mut extra = nested.instances[1].clone();
                    extra.number += 100;
                    extra.catalog_name = "Screen.slots.2".to_string();
                    nested.instances.push(extra);
                }
            }
        }
    })
    .expect_err("the model is refused");
    assert!(
        messages.iter().any(|message| message.contains(
            "nested member `Screen.slots` lists 3 instance(s) in the model, and its count is 2"
        )),
        "{messages:?}"
    );
}

/// A named nested member, `slot : Widget`, whose interface has a call.
const NAMED_SLOT: &str = r#"
package face.nested.named

/// A level.
type Level : integer [0..100]

/// A widget.
interface Widget {
  /// Sets the level.
  command setLevel(level: Level) @[..50ms]
}

/// A screen with no call of its own.
interface Screen {
  /// The widget.
  slot : Widget
}
"#;

/// Applies `edit` to the instances of every nested member of `model`.
fn edit_instances(
    model: &mut ridl_ir::codegen::v1::Model,
    mut edit: impl FnMut(&mut Vec<ridl_ir::codegen::v1::NestedInstanceSlot>),
) {
    for interface in &mut model.interfaces {
        for slot in &mut interface.slots {
            if let Some(ridl_ir::codegen::v1::interaction_slot::Occupant::Nested(nested)) =
                slot.occupant.as_mut()
            {
                edit(&mut nested.instances);
            }
        }
    }
}

/// A named member has one instance: a model that lists none for it is
/// refused with an error that names the member, and the backend does not
/// panic.
#[test]
fn a_named_nested_member_without_its_instance_is_refused_by_the_contract() {
    contract_over(NAMED_SLOT, |_| {}).expect("the model as lowered is generated");
    let messages = contract_over(NAMED_SLOT, |model| {
        edit_instances(model, |instances| instances.clear());
    })
    .expect_err("the model is refused");
    assert!(
        messages.iter().any(|message| message.contains(
            "nested member `Screen.slot` lists 0 instance(s) in the model, and its count is 1"
        )),
        "{messages:?}"
    );
}

/// A named member has one instance: a model that lists two for it is
/// refused.
#[test]
fn a_named_nested_member_with_a_second_instance_is_refused_by_the_contract() {
    let messages = contract_over(NAMED_SLOT, |model| {
        edit_instances(model, |instances| {
            let mut extra = instances[0].clone();
            extra.number += 100;
            extra.catalog_name = "Screen.slot.1".to_string();
            instances.push(extra);
        });
    })
    .expect_err("the model is refused");
    assert!(
        messages.iter().any(|message| message.contains(
            "nested member `Screen.slot` lists 2 instance(s) in the model, and its count is 1"
        )),
        "{messages:?}"
    );
}

/// An outer interface that the pipeline skips for a reason of its own and
/// that nests an interface the pipeline skips: `generate_pipeline` and the
/// backend contract, which reaches the pipeline with the model alone, give
/// the same output, in which both interfaces are skipped with their notes.
#[test]
fn a_skipped_outer_that_nests_a_skipped_interface_is_skipped_by_both_entry_points() {
    let source = r#"
package face.nested.both

/// A rate.
type Rate : float

/// Skipped: its clause has no exact binary64 value.
interface Bounds {
  /// Sets the rate.
  command set(rate: Rate) @[..1s] [require rate == 0.1]
}

/// Skipped for its own clause, and it nests `Bounds`.
interface Screen {
  /// Sets the screen's rate.
  command go(rate: Rate) @[..1s] [require rate == 0.3]
  /// The bounds.
  bounds : Bounds
}
"#;
    let output = ridlc::compile("nested_both.ridl", source);
    let pipeline = generate_pipeline(&output.package, &[WireEncoding::FlatBuffers], false, &[])
        .map(|generated| generated.rust_source)
        .map_err(|error| vec![error.message]);
    let contract = contract_over(source, |_| {});
    let pipeline = pipeline.expect("generate_pipeline skips both interfaces");
    let contract = contract.expect("the contract skips both interfaces");
    assert!(
        contract.ends_with(&pipeline),
        "the two entry points agree:\n{pipeline}\n---\n{contract}"
    );
    for name in ["Bounds", "Screen"] {
        assert!(
            pipeline.contains(&format!("const __RIDL_NO_FACE_{name}: () = ();")),
            "{name} is skipped with its note:\n{pipeline}"
        );
    }
}
