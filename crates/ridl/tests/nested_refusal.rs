//! Integration tests for the refusal of nested interface members (ADR-0037
//! decision 7): the build entry point refuses every codegen plugin whose
//! `[backend.<name>]` table does not set `nested-members = true`, before
//! anything is written (RIDL-167). Every in-tree emit accepts a nested member.
//! The codegen request carries a nested
//! member, and a plugin whose table sets the key receives it. The proto3,
//! FlatBuffers and podbuf emits accept a nested member and write nothing for
//! it. The deployment emit accepts it and lists each instance. The TypeScript
//! emit generates a nested member, a stream member and an upload of the nested
//! interface included, and one whose interface another package of the unit
//! declares, and, with `codec = true`, refuses a nested interface of another
//! package that gets no codec module (RIDL-168). It treats a nested member of
//! an inline service body as one of a declared interface.
//! The rsdl lowering accepts a service that lists an interface that nests. A
//! nested member that names an interface of another unit is RIDL-166. The Rust
//! emit generates a nested member, a stream member and an upload of the nested
//! interface included, and refuses a nested interface the Rust emitter skips
//! (RIDL-168).

use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::atomic::{AtomicUsize, Ordering};

/// A unique directory under the system temp dir, removed on drop.
struct TempDir(PathBuf);

impl TempDir {
    fn new(label: &str) -> Self {
        static COUNTER: AtomicUsize = AtomicUsize::new(0);
        let mut path = std::env::temp_dir();
        path.push(format!(
            "ridl-nested-refusal-{label}-{}-{}",
            std::process::id(),
            COUNTER.fetch_add(1, Ordering::SeqCst),
        ));
        std::fs::create_dir_all(&path).expect("create the temp dir");
        Self(path)
    }

    fn path(&self) -> &Path {
        &self.0
    }
}

impl Drop for TempDir {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

/// Runs `ridl` with `args`, returning `(exit_code, stdout, stderr)`.
fn ridl(args: &[&std::ffi::OsStr]) -> (i32, String, String) {
    let output = Command::new(env!("CARGO_BIN_EXE_ridl"))
        .args(args)
        .output()
        .expect("the ridl binary must run");
    let code = output.status.code().expect("the process exits with a code");
    (
        code,
        String::from_utf8_lossy(&output.stdout).into_owned(),
        String::from_utf8_lossy(&output.stderr).into_owned(),
    )
}

/// A fixture workspace of `fixtures/nested-members/`.
fn fixture(name: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests/fixtures/nested-members")
        .join(name)
}

/// Copies the fixture `name` into `into`, so a command that writes beside the
/// sources leaves the repository alone.
fn copy_fixture(name: &str, into: &Path) -> PathBuf {
    fn copy(from: &Path, to: &Path) {
        std::fs::create_dir_all(to).expect("create the copy");
        for entry in std::fs::read_dir(from).expect("read the fixture") {
            let entry = entry.expect("read an entry");
            let target = to.join(entry.file_name());
            if entry.file_type().expect("a file type").is_dir() {
                copy(&entry.path(), &target);
            } else {
                std::fs::copy(entry.path(), target).expect("copy a file");
            }
        }
    }
    let target = into.join(name);
    copy(&fixture(name), &target);
    target
}

/// `ridl build <root> --out-dir <out> --emit <emit>`.
fn build(root: &Path, out: &Path, emit: &str) -> (i32, String, String) {
    ridl(&[
        "build".as_ref(),
        root.as_os_str(),
        "--out-dir".as_ref(),
        out.as_os_str(),
        "--emit".as_ref(),
        emit.as_ref(),
    ])
}

/// Whether `dir` holds no file: the directory is absent or empty.
fn holds_nothing(dir: &Path) -> bool {
    std::fs::read_dir(dir).is_ok_and(|mut entries| entries.next().is_none()) || !dir.exists()
}

/// Asserts that a build of the fixture `unit` that runs the refused plugin
/// `ridlc-gen-probe` was refused with RIDL-167 at the member, that the plugin
/// did not run, and that `out` holds nothing.
fn assert_plugin_refused(code: i32, stderr: &str, out: &Path, marker: &Path) {
    assert_eq!(code, 1, "the build is refused, stderr:\n{stderr}");
    assert!(stderr.contains("RIDL-167"), "stderr:\n{stderr}");
    assert!(
        stderr.contains("`Screen.slots` nests `Widget`"),
        "the member and the interface are named:\n{stderr}"
    );
    assert!(
        stderr.contains("screen.ridl:11"),
        "the member is the location:\n{stderr}"
    );
    assert!(
        stderr.contains("`ridlc-gen-probe`"),
        "the plugin is named:\n{stderr}"
    );
    assert!(!marker.exists(), "the plugin ran");
    assert!(holds_nothing(out), "the build wrote a file");
}

#[test]
fn build_writes_the_codegen_model_of_a_nested_unit() {
    let out = TempDir::new("codegen-model");
    let (code, _, stderr) = build(&fixture("unit"), out.path(), "codegen-model");
    assert_eq!(code, 0, "stderr:\n{stderr}");
    let json =
        std::fs::read_to_string(out.path().join("app.codegen.json")).expect("the codegen model");
    assert!(json.contains("\"nested\""), "{json}");
}

/// `--emit catalog` of a unit that holds a nested member writes the catalog
/// descriptor, with one row per instance that names the outer interface.
#[test]
fn build_writes_the_catalog_of_a_nested_unit() {
    let out = TempDir::new("catalog");
    let (code, _, stderr) = build(&fixture("unit"), out.path(), "catalog");
    assert_eq!(code, 0, "stderr:\n{stderr}");
    let bytes =
        std::fs::read(out.path().join("app.catalog.binfb")).expect("the catalog descriptor");
    let catalog = ridl_descriptor::verify(&bytes).expect("a valid descriptor");
    let rows: Vec<_> = catalog
        .interfaces()
        .unwrap()
        .iter()
        .map(|row| {
            let row = row.unwrap();
            let outer = row.nested_in().unwrap().map(|of| {
                (
                    of.outer().unwrap(),
                    of.member().unwrap().to_owned(),
                    of.index().unwrap(),
                )
            });
            (row.name().unwrap().to_owned(), row.number().unwrap(), outer)
        })
        .collect();
    let screen = rows
        .iter()
        .find(|row| row.0 == "Screen")
        .expect("the row of Screen")
        .1;
    let instances: Vec<_> = rows
        .iter()
        .filter_map(|(name, _, outer)| Some((name.as_str(), outer.clone()?)))
        .collect();
    assert_eq!(
        instances,
        [
            ("Screen.slots.0", (screen, "slots".to_owned(), Some(0))),
            ("Screen.slots.1", (screen, "slots".to_owned(), Some(1))),
        ]
    );
}

/// A refused plugin beside an emit writes nothing for the emit either, whether
/// the emit is the codegen model, the Rust crate or a wire emit.
#[cfg(unix)]
#[test]
fn a_refused_plugin_beside_an_accepted_emit_writes_nothing() {
    for emit in [
        "codegen-model",
        "rust",
        "typescript",
        "proto",
        "flatbuffers",
        "podbuf",
    ] {
        let dir = TempDir::new(&format!("mixed-{emit}"));
        let marker = dir.path().join("ran");
        let script = probe_plugin(dir.path(), "probe", &marker);
        let out = dir.path().join("out");
        let (code, _, stderr) = ridl(&[
            "build".as_ref(),
            fixture("unit").as_os_str(),
            "--out-dir".as_ref(),
            out.as_os_str(),
            "--emit".as_ref(),
            emit.as_ref(),
            "--plugin".as_ref(),
            format!("probe={}", script.display()).as_ref(),
        ]);
        assert_plugin_refused(code, &stderr, &out, &marker);
    }
}

/// `--emit rust` of a unit that holds a nested member writes the crate, with
/// the outer interface's instance table and the accessor of each view.
#[test]
fn build_writes_rust_for_a_nested_unit() {
    let out = TempDir::new("rust");
    let (code, _, stderr) = build(&fixture("unit"), out.path(), "rust");
    assert_eq!(code, 0, "stderr:\n{stderr}");
    let source = std::fs::read_to_string(out.path().join("app.rs")).expect("the generated crate");
    assert!(source.contains("const NESTED"), "{source}");
    assert!(source.contains("pub fn slots("), "{source}");
    assert!(
        source.contains("index: ::core::primitive::usize"),
        "{source}"
    );
}

/// `--emit rust` generates a nested interface that has a stream member and an
/// upload, and writes the crate.
#[test]
fn the_rust_emit_accepts_a_stream_member_of_a_nested_interface() {
    let out = TempDir::new("streamed");
    let dir = out.path().join("out");
    let (code, _, stderr) = build(&fixture("streamed"), &dir, "rust");
    assert_eq!(code, 0, "stderr:\n{stderr}");
    assert!(!stderr.contains("RIDL-168"), "{stderr}");
    let source = std::fs::read_to_string(dir.join("app.rs")).expect("the generated crate");
    assert!(source.contains("pub fn slots("), "{source}");
}

/// The catalog descriptor carries a nested interface's stream members, so
/// the catalog build raises no RIDL-168.
#[test]
fn ridl_168_is_not_raised_for_the_catalog() {
    let out = TempDir::new("streamed-catalog");
    let (code, _, stderr) = build(&fixture("streamed"), out.path(), "catalog");
    assert_eq!(code, 0, "stderr:\n{stderr}");
    assert!(!stderr.contains("RIDL-168"), "{stderr}");
}

/// The deployment descriptor carries the rows of a nested interface and no
/// payload, so RIDL-168 is not raised for it.
#[test]
fn ridl_168_is_not_raised_for_the_deployment() {
    let out = TempDir::new("streamed-deployment");
    let root = copy_fixture("streamed", out.path());
    let source = root.join("screen.ridl");
    let mut text = std::fs::read_to_string(&source).expect("read the source");
    text.push_str("\nservice Display : Screen\n");
    std::fs::write(&source, text).expect("write the source");
    std::fs::write(
        root.join("system.rsdl"),
        "package app\n\nsystem Vehicle { Panel }\n\ncomponent Panel { offers Display }\n\n\
         deployment Bench for Vehicle {\n  machine Hpc { Panel }\n}\n",
    )
    .expect("write the system");
    let dir = out.path().join("out");
    let (code, _, stderr) = build(&root, &dir, "deployment");
    assert_eq!(code, 0, "stderr:\n{stderr}");
    assert!(!stderr.contains("RIDL-168"), "{stderr}");
    assert!(!holds_nothing(&dir), "the build wrote the descriptor");
}

/// RIDL-168 refuses a nested member whose interface the Rust emitter skips,
/// here for a clause it cannot translate, when the nested interface is
/// declared by another package of the unit, which the backend's request for
/// the outer package does not show. The message names the member, the
/// nested interface and the reason, and the build writes nothing.
#[test]
fn ridl_168_refuses_a_nested_interface_the_rust_emitter_skips() {
    let out = TempDir::new("skipped");
    let dir = out.path().join("out");
    let (code, _, stderr) = build(&fixture("skipped"), &dir, "rust");
    assert_eq!(code, 1, "stderr:\n{stderr}");
    assert_eq!(stderr.matches("RIDL-168").count(), 1, "stderr:\n{stderr}");
    assert!(
        stderr.contains("`Screen.slots` nests `app.parts.Widget`, which the Rust emitter skips"),
        "{stderr}"
    );
    assert!(stderr.contains("rate == 0.1"), "the reason:\n{stderr}");
    assert!(stderr.contains("screen.ridl:6"), "at the member:\n{stderr}");
    assert!(holds_nothing(&dir), "the build wrote a file");
    let (code, _, stderr) = build(&fixture("skipped"), &out.path().join("catalog"), "catalog");
    assert_eq!(code, 0, "the catalog is built, stderr:\n{stderr}");
}

/// `--emit typescript` of a unit that holds a nested member writes the
/// domain module; with the codec option and the FlatBuffers emit it also
/// writes the codec module, which holds the nested entry.
#[test]
fn build_writes_typescript_for_a_nested_unit() {
    let out = TempDir::new("typescript");
    let (code, _, stderr) = build(&fixture("unit"), out.path(), "typescript");
    assert_eq!(code, 0, "stderr:\n{stderr}");
    assert!(!stderr.contains("RIDL-167"), "{stderr}");
    assert!(out.path().join("app.ts").exists(), "the domain module");
    assert!(!out.path().join("app.codec.ts").exists(), "no codec option");

    let copies = TempDir::new("typescript-codec");
    let root = copy_fixture("unit", copies.path());
    let manifest = root.join("ridl.toml");
    let mut text = std::fs::read_to_string(&manifest).expect("read the manifest");
    text.push_str("\n[backend.typescript]\ncodec = true\n");
    std::fs::write(&manifest, text).expect("write the manifest");
    let dir = copies.path().join("out");
    let (code, _, stderr) = ridl(&[
        "build".as_ref(),
        root.as_os_str(),
        "--out-dir".as_ref(),
        dir.as_os_str(),
        "--emit".as_ref(),
        "typescript".as_ref(),
        "--emit".as_ref(),
        "flatbuffers".as_ref(),
    ]);
    assert_eq!(code, 0, "stderr:\n{stderr}");
    let codec = std::fs::read_to_string(dir.join("app.codec.ts")).expect("the codec module");
    assert!(codec.contains("kind: \"nested\""), "{codec}");
}

/// `--emit typescript` accepts a nested interface that has a stream member and
/// an upload, alone and beside `--emit rust`. The unit has no codec option, so
/// the TypeScript output is the domain module only.
#[test]
fn the_typescript_emit_accepts_a_stream_member_of_a_nested_interface() {
    let out = TempDir::new("streamed-typescript");
    let dir = out.path().join("out");
    let (code, _, stderr) = build(&fixture("streamed"), &dir, "typescript");
    assert_eq!(code, 0, "stderr:\n{stderr}");
    assert!(!stderr.contains("RIDL-168"), "{stderr}");
    assert!(dir.join("app.ts").exists(), "the domain module");

    let both = out.path().join("both");
    let (code, _, stderr) = ridl(&[
        "build".as_ref(),
        fixture("streamed").as_os_str(),
        "--out-dir".as_ref(),
        both.as_os_str(),
        "--emit".as_ref(),
        "rust".as_ref(),
        "--emit".as_ref(),
        "typescript".as_ref(),
    ]);
    assert_eq!(code, 0, "stderr:\n{stderr}");
    assert!(!stderr.contains("RIDL-168"), "{stderr}");
    assert!(both.join("app.ts").exists(), "the domain module");
    assert!(both.join("app.rs").exists(), "the generated crate");
}

/// A nested interface that another package of the unit declares builds for the
/// TypeScript emit, with and without the codec option. With the option, the
/// codec module of each package is written; without it, no codec module is.
#[test]
fn a_nested_interface_of_another_package_builds_for_typescript() {
    let out = TempDir::new("other-package");
    let dir = out.path().join("out");
    let (code, _, stderr) = build(&fixture("other-package"), &dir, "typescript");
    assert_eq!(code, 0, "stderr:\n{stderr}");
    assert!(!stderr.contains("RIDL-168"), "{stderr}");
    assert!(dir.join("app.ts").exists(), "the types module is written");
    assert!(
        !dir.join("app.codec.ts").exists() && !dir.join("app.parts.codec.ts").exists(),
        "no codec module without the codec option"
    );

    let root = copy_fixture("other-package", out.path());
    let manifest = root.join("ridl.toml");
    let mut text = std::fs::read_to_string(&manifest).expect("read the manifest");
    text.push_str("\n[backend.typescript]\ncodec = true\n");
    std::fs::write(&manifest, text).expect("write the manifest");
    let dir = out.path().join("codec");
    let (code, _, stderr) = build(&root, &dir, "typescript");
    assert_eq!(code, 0, "stderr:\n{stderr}");
    let outer = std::fs::read_to_string(dir.join("app.codec.ts")).expect("app.codec.ts");
    assert!(
        dir.join("app.parts.codec.ts").exists(),
        "the other package gets its codec module"
    );
    assert!(
        outer.contains("app_parts_codec.newWidgetClientView("),
        "the outer module reaches the other package through its factory"
    );

    let (code, _, stderr) = build(&fixture("other-package"), &out.path().join("rust"), "rust");
    assert_eq!(code, 0, "the Rust emit builds it, stderr:\n{stderr}");
}

/// A nested interface whose package gets no codec module (the interface has no
/// member, so the package has no payload type and no stream call) is refused for
/// the TypeScript emit with the codec option, at the nested member, and the
/// build writes nothing. Without the option no module is written, so the same
/// unit builds.
#[test]
fn ridl_168_refuses_a_nested_interface_of_a_package_without_a_codec_module() {
    let out = TempDir::new("no-codec-module");
    let root = copy_fixture("no-codec-module", out.path());
    let (code, _, stderr) = build(&root, &out.path().join("plain"), "typescript");
    assert_eq!(code, 0, "no codec option, stderr:\n{stderr}");

    let manifest = root.join("ridl.toml");
    let mut text = std::fs::read_to_string(&manifest).expect("read the manifest");
    text.push_str("\n[backend.typescript]\ncodec = true\n");
    std::fs::write(&manifest, text).expect("write the manifest");
    let dir = out.path().join("codec");
    let (code, _, stderr) = build(&root, &dir, "typescript");
    assert_eq!(code, 1, "stderr:\n{stderr}");
    assert_eq!(stderr.matches("RIDL-168").count(), 1, "stderr:\n{stderr}");
    assert!(
        stderr.contains("`Screen.plate` nests `app.parts.Plate`")
            && stderr.contains("gets no codec module"),
        "{stderr}"
    );
    assert!(stderr.contains("screen.ridl:6"), "at `plate`:\n{stderr}");
    assert!(holds_nothing(&dir), "the build wrote a file");
}

/// A build that asks for `rust` and `typescript` together builds a nested
/// interface of another package, and on a unit that also holds a nested
/// interface the Rust emitter skips, reports the skip refusal once.
#[test]
fn ridl_168_for_both_emits_reports_each_refusal_once() {
    let out = TempDir::new("both-emits");
    let both = |name: &str, dir: &Path| {
        ridl(&[
            "build".as_ref(),
            fixture(name).as_os_str(),
            "--out-dir".as_ref(),
            dir.as_os_str(),
            "--emit".as_ref(),
            "rust".as_ref(),
            "--emit".as_ref(),
            "typescript".as_ref(),
        ])
    };
    let dir = out.path().join("other-package");
    let (code, _, stderr) = both("other-package", &dir);
    assert_eq!(code, 0, "stderr:\n{stderr}");
    assert!(!stderr.contains("RIDL-168"), "{stderr}");
    let dir = out.path().join("skipped");
    let (code, _, stderr) = both("skipped", &dir);
    assert_eq!(code, 1, "stderr:\n{stderr}");
    assert_eq!(stderr.matches("RIDL-168").count(), 1, "stderr:\n{stderr}");
    assert_eq!(
        stderr.matches("which the Rust emitter skips").count(),
        1,
        "{stderr}"
    );
    assert!(holds_nothing(&dir), "the build wrote a file");
}

/// The skipped-interaction refusal is the Rust emit's alone: the TypeScript
/// emitter skips no interface for a contract clause.
#[test]
fn ridl_168_for_a_skipped_interface_is_not_raised_for_typescript() {
    let out = TempDir::new("skipped-typescript");
    let (code, _, stderr) = build(&fixture("skipped"), out.path(), "flatbuffers");
    assert_eq!(code, 0, "stderr:\n{stderr}");
    let dir = out.path().join("ts");
    let (code, _, stderr) = build(&fixture("skipped"), &dir, "typescript");
    assert_eq!(code, 0, "stderr:\n{stderr}");
    assert!(!stderr.contains("RIDL-168"), "{stderr}");
}

/// Without an encoding in `[backend.rust]` the Rust emitter generates no face,
/// so it skips no interface for a clause it cannot translate, and the same
/// unit builds with no RIDL-168.
#[test]
fn ridl_168_is_not_raised_without_a_rust_encoding() {
    let out = TempDir::new("skipped-no-encoding");
    let root = copy_fixture("skipped", out.path());
    let manifest = root.join("ridl.toml");
    let text = std::fs::read_to_string(&manifest).expect("read the manifest");
    let without = text.replace("[backend.rust]\nencodings = [\"flatbuffers\"]\n", "");
    assert_ne!(without, text, "the manifest lists a Rust encoding");
    std::fs::write(&manifest, without).expect("write the manifest");
    let (code, _, stderr) = build(&root, &out.path().join("out"), "rust");
    assert_eq!(code, 0, "stderr:\n{stderr}");
    assert!(!stderr.contains("RIDL-168"), "{stderr}");
}

/// The proto3, FlatBuffers and podbuf emits accept a nested member. The
/// proto3 and FlatBuffers outputs hold the `WidgetOrdinal` table of the nested
/// interface once, the podbuf output holds the head of its payload type
/// `Level`, and none holds anything for the member `slots`.
#[test]
fn build_writes_the_wire_emits_of_a_nested_unit() {
    for (emit, file) in [
        ("proto", "app.proto"),
        ("flatbuffers", "app.fbs"),
        ("podbuf", "app.h"),
    ] {
        let out = TempDir::new(emit);
        let (code, _, stderr) = build(&fixture("unit"), out.path(), emit);
        assert_eq!(code, 0, "{emit}, stderr:\n{stderr}");
        assert!(!stderr.contains("RIDL-167"), "{emit}: {stderr}");
        let text = std::fs::read_to_string(out.path().join(file)).expect("the output");
        assert!(
            !text.to_lowercase().contains("slots"),
            "{emit} names the member:\n{text}"
        );
        assert_wire_output(emit, &text, &[("level", 1)], &[("brightness", 1)]);
    }
}

/// The exact identity table of the interface `name` for the wire `emit`, from
/// its interactions as (name, ordinal) pairs: a nested member takes no row,
/// so an ordinal that follows it leaves a gap, and no `reserved` is written.
fn ordinal_table(emit: &str, name: &str, rows: &[(&str, u32)]) -> String {
    let screaming = |text: &str| {
        let mut out = String::new();
        for (i, c) in text.chars().enumerate() {
            if c.is_uppercase() && i > 0 {
                out.push('_');
            }
            out.push(c.to_ascii_uppercase());
        }
        out
    };
    let mut table = String::new();
    if emit == "proto" {
        table.push_str(&format!("enum {name}Ordinal {{\n"));
        let prefix = format!("{}_ORDINAL", screaming(name));
        table.push_str(&format!("  {prefix}_UNSPECIFIED = 0;\n"));
        for (row, ordinal) in rows {
            table.push_str(&format!("  {prefix}_{} = {ordinal};\n", screaming(row)));
        }
    } else {
        table.push_str(&format!("enum {name}Ordinal : uint {{\n"));
        for (row, ordinal) in rows {
            table.push_str(&format!("  {} = {ordinal},\n", screaming(row)));
        }
    }
    table.push_str("}\n");
    table
}

/// Asserts that the proto3 or FlatBuffers `text` holds the exact identity
/// tables of `Widget` and `Screen`, once each, and no `reserved` slot; the
/// podbuf `text` holds the head of the payload type `Level`.
fn assert_wire_output(emit: &str, text: &str, widget: &[(&str, u32)], screen: &[(&str, u32)]) {
    if emit == "podbuf" {
        assert!(text.contains("app_level_head"), "{emit}:\n{text}");
        return;
    }
    for (name, rows) in [("Widget", widget), ("Screen", screen)] {
        let table = ordinal_table(emit, name, rows);
        assert_eq!(text.matches(&table).count(), 1, "{emit}:\n{text}");
        assert_eq!(
            text.matches(&format!("enum {name}Ordinal")).count(),
            1,
            "{emit}:\n{text}"
        );
    }
    assert!(!text.contains("reserved"), "{emit}:\n{text}");
}

/// The wire emits also accept a unit whose nested interface declares a
/// stream member and an upload, whose outer interface has a signal after its
/// nested members, and a system whose service lists an interface that nests.
/// Each writes the exact tables, with a gap in the ordinals of `Screen`
/// where the members are, and nothing for the members.
#[test]
fn the_wire_emits_accept_a_streamed_unit_and_a_system() {
    type Table<'a> = &'a [(&'a str, u32)];
    let cases: [(&str, Table, Table); 2] = [
        (
            "streamed",
            &[("level", 1), ("feed", 2), ("put", 3)],
            &[("brightness", 1), ("contrast", 4)],
        ),
        ("system", &[("level", 1)], &[("brightness", 1)]),
    ];
    for (name, widget, screen) in cases {
        for (emit, file) in [
            ("proto", "app.proto"),
            ("flatbuffers", "app.fbs"),
            ("podbuf", "app.h"),
        ] {
            let out = TempDir::new(&format!("{name}-{emit}"));
            let (code, _, stderr) = build(&fixture(name), out.path(), emit);
            assert_eq!(code, 0, "{name} {emit}, stderr:\n{stderr}");
            let text = std::fs::read_to_string(out.path().join(file)).expect("the output");
            let lower = text.to_lowercase();
            assert!(
                !lower.contains("slots") && !lower.contains("other"),
                "{name} {emit} names a member:\n{text}"
            );
            assert_wire_output(emit, &text, widget, screen);
        }
    }
}

/// A nested interface declared by another package of the unit is written by
/// the package that declares it, and the package of the member names nothing
/// of it.
#[test]
fn the_wire_emits_write_a_nested_interface_of_another_package_once() {
    for (emit, ext) in [("proto", "proto"), ("flatbuffers", "fbs"), ("podbuf", "h")] {
        let out = TempDir::new(&format!("skipped-{emit}"));
        let (code, _, stderr) = build(&fixture("skipped"), out.path(), emit);
        assert_eq!(code, 0, "{emit}, stderr:\n{stderr}");
        let holder = std::fs::read_to_string(out.path().join(format!("app.holder.{ext}")))
            .expect("the holder output");
        assert!(
            !holder.contains("Widget") && !holder.to_lowercase().contains("slots"),
            "{emit}:\n{holder}"
        );
        let parts = std::fs::read_to_string(out.path().join(format!("app.parts.{ext}")))
            .expect("the parts output");
        if emit == "podbuf" {
            assert!(!holder.contains("app_parts_"), "{emit}:\n{holder}");
            assert_eq!(
                parts.matches("typedef struct app_parts_rate_head").count(),
                1,
                "{emit}:\n{parts}"
            );
        } else {
            assert_eq!(
                parts.matches("WidgetOrdinal").count(),
                1,
                "{emit}:\n{parts}"
            );
        }
    }
}

#[test]
fn build_writes_ir_emits() {
    let out = TempDir::new("ir");
    let (code, _, stderr) = build(&fixture("unit"), out.path(), "ir-json");
    assert_eq!(code, 0, "an IR dump is allowed, stderr:\n{stderr}");
    let dump = std::fs::read_to_string(out.path().join("app.ir.json")).expect("the IR dump");
    assert!(dump.contains("nestedMember"), "{dump}");
}

/// A unit that holds a nesting interface (`Screen`) is built with an IR emit,
/// with the Rust emit and with the deployment descriptor emit, when the
/// deployed component (`Panel`) offers only an interface that does not nest.
/// The descriptor holds no row for `Screen` or for its instances; the rows of
/// a deployed nesting interface are checked by
/// `a_system_whose_service_nests_writes_a_deployment_descriptor` in
/// `crates/ridlc/tests/deployment_descriptor.rs`.
#[test]
fn a_deployment_follows_the_ir_rule() {
    let out = TempDir::new("deployment");
    let run = |emit: &str, dir: &Path| {
        ridl(&[
            "build".as_ref(),
            fixture("deployment").as_os_str(),
            "--out-dir".as_ref(),
            dir.as_os_str(),
            "--emit".as_ref(),
            emit.as_ref(),
            "--deployment".as_ref(),
            "Bench".as_ref(),
        ])
    };
    let (code, _, stderr) = run("ir-json", out.path());
    assert_eq!(code, 0, "an IR dump is allowed, stderr:\n{stderr}");
    let (code, _, stderr) = run("rust", &out.path().join("rust"));
    assert_eq!(code, 0, "the Rust emit is allowed, stderr:\n{stderr}");
    let written = out.path().join("written-deployment");
    let (code, _, stderr) = run("deployment", &written);
    assert_eq!(code, 0, "the deployment emit is allowed, stderr:\n{stderr}");
    assert!(
        written.join("app.bench.deployment.binfb").exists(),
        "the build wrote no descriptor"
    );
    let descriptor = written.join("app.bench.deployment.binfb");
    let (code, stdout, stderr) = ridl(&["describe".as_ref(), descriptor.as_os_str()]);
    assert_eq!(code, 0, "stderr:\n{stderr}");
    let json: serde_json::Value = serde_json::from_str(&stdout).expect("strict JSON");
    let names: Vec<&str> = json["interfaces"]
        .as_array()
        .expect("the interface rows")
        .iter()
        .map(|row| row["name"].as_str().expect("a row name"))
        .collect();
    assert_eq!(names, ["Widget"]);
}

#[test]
fn a_unit_without_nested_members_still_builds() {
    let out = TempDir::new("plain");
    let (code, _, stderr) = build(&fixture("plain"), out.path(), "rust");
    assert_eq!(code, 0, "stderr:\n{stderr}");
    assert!(out.path().join("app.rs").exists());
}

/// Writes an executable plugin script `ridlc-gen-<language>` that writes its
/// standard input to `marker` when it runs, answers with one file
/// `probe/answer.txt` and no diagnostic, and returns its path.
#[cfg(unix)]
fn probe_plugin(dir: &Path, language: &str, marker: &Path) -> PathBuf {
    use std::os::unix::fs::PermissionsExt;

    let script = dir.join(format!("ridlc-gen-{language}"));
    std::fs::write(
        &script,
        format!(
            "#!/bin/sh\ncat > '{}'\n\
             printf '{{\"files\": [{{\"path\": \"probe/answer.txt\", \"text\": \"answered\"}}], \
             \"diagnostics\": []}}\\n'\n",
            marker.display()
        ),
    )
    .expect("write the plugin");
    std::fs::set_permissions(&script, std::fs::Permissions::from_mode(0o755))
        .expect("make the plugin executable");
    script
}

/// Copies the fixture `unit` and appends `manifest` to its root manifest.
fn unit_with_manifest(into: &Path, manifest: &str) -> PathBuf {
    fixture_with_manifest("unit", into, manifest)
}

/// Copies the fixture `name` and appends `manifest` to its root manifest.
fn fixture_with_manifest(name: &str, into: &Path, manifest: &str) -> PathBuf {
    let root = copy_fixture(name, into);
    let path = root.join("ridl.toml");
    let mut text = std::fs::read_to_string(&path).expect("read the manifest");
    text.push_str(manifest);
    std::fs::write(&path, text).expect("write the manifest");
    root
}

/// Copies the fixture `name` and sets the key in its `[backend.rust]` table.
fn fixture_with_the_key_for_rust(name: &str, into: &Path) -> PathBuf {
    let root = copy_fixture(name, into);
    let path = root.join("ridl.toml");
    let text = std::fs::read_to_string(&path).expect("read the manifest");
    let keyed = text.replace(
        "encodings = [\"flatbuffers\"]\n",
        "encodings = [\"flatbuffers\"]\nnested-members = true\n",
    );
    assert_ne!(keyed, text, "the manifest lists a Rust encoding");
    std::fs::write(&path, keyed).expect("write the manifest");
    root
}

/// A plugin whose table does not set `nested-members = true` is refused
/// before it runs, and the message names the plugin and the table.
#[cfg(unix)]
#[test]
fn build_refuses_a_plugin_whose_table_does_not_declare_nested_members() {
    let dir = TempDir::new("plugin");
    let marker = dir.path().join("ran");
    let script = probe_plugin(dir.path(), "probe", &marker);
    let out = dir.path().join("out");
    let (code, _, stderr) = ridl(&[
        "build".as_ref(),
        fixture("unit").as_os_str(),
        "--out-dir".as_ref(),
        out.as_os_str(),
        "--emit".as_ref(),
        "ir-json".as_ref(),
        "--plugin".as_ref(),
        format!("probe={}", script.display()).as_ref(),
    ]);
    assert_eq!(code, 1, "stderr:\n{stderr}");
    assert!(stderr.contains("RIDL-167"), "stderr:\n{stderr}");
    assert!(
        stderr.contains("`ridlc-gen-probe`"),
        "the plugin is named, stderr:\n{stderr}"
    );
    assert!(
        stderr.contains("`Screen.slots` nests `Widget`, and `[backend.probe]` does not set"),
        "the member, the interface and the table are named in place:\n{stderr}"
    );
    assert!(
        stderr.contains("nested-members = true"),
        "stderr:\n{stderr}"
    );
    assert!(stderr.contains("screen.ridl:11"), "stderr:\n{stderr}");
    assert!(!marker.exists(), "the plugin ran");
    assert!(holds_nothing(&out), "the build wrote a file");
}

/// The refusal names the first plugin, in command-line order, whose table
/// does not set the key. The order `a`, `c`, `b` is not alphabetical.
#[cfg(unix)]
#[test]
fn the_refusal_names_the_first_plugin_without_the_key() {
    let dir = TempDir::new("plugin-first");
    let marker = dir.path().join("ran");
    let a = probe_plugin(dir.path(), "a", &marker);
    let b = probe_plugin(dir.path(), "b", &marker);
    let c = probe_plugin(dir.path(), "c", &marker);
    let root = unit_with_manifest(dir.path(), "\n[backend.a]\nnested-members = true\n");
    let out = dir.path().join("out");
    let (code, _, stderr) = ridl(&[
        "build".as_ref(),
        root.as_os_str(),
        "--out-dir".as_ref(),
        out.as_os_str(),
        "--plugin".as_ref(),
        format!("a={}", a.display()).as_ref(),
        "--plugin".as_ref(),
        format!("c={}", c.display()).as_ref(),
        "--plugin".as_ref(),
        format!("b={}", b.display()).as_ref(),
    ]);
    assert_eq!(code, 1, "stderr:\n{stderr}");
    assert!(stderr.contains("`ridlc-gen-c`"), "stderr:\n{stderr}");
    assert!(!stderr.contains("`ridlc-gen-a`"), "stderr:\n{stderr}");
    assert!(!stderr.contains("`ridlc-gen-b`"), "stderr:\n{stderr}");
    assert!(!marker.exists(), "a plugin ran");
    assert!(holds_nothing(&out), "the build wrote a file");
}

/// The table is the one of the language of `--plugin <language>=<path>`, not
/// one named after the file, and a plugin whose table sets the key is built.
#[cfg(unix)]
#[test]
fn a_plugin_whose_table_sets_the_key_is_run() {
    let dir = TempDir::new("plugin-key");
    let marker = dir.path().join("ran");
    let script = probe_plugin(dir.path(), "other", &marker);
    let renamed = dir.path().join("renamed-plugin");
    std::fs::rename(&script, &renamed).expect("rename the plugin");
    let root = unit_with_manifest(dir.path(), "\n[backend.probe]\nnested-members = true\n");
    let out = dir.path().join("out");
    let (code, _, stderr) = ridl(&[
        "build".as_ref(),
        root.as_os_str(),
        "--out-dir".as_ref(),
        out.as_os_str(),
        "--plugin".as_ref(),
        format!("probe={}", renamed.display()).as_ref(),
    ]);
    assert_eq!(code, 0, "stderr:\n{stderr}");
    assert!(!stderr.contains("RIDL-167"), "stderr:\n{stderr}");
    assert_eq!(
        std::fs::read_to_string(out.join("probe/answer.txt")).expect("the answered file"),
        "answered"
    );
    let request = std::fs::read(&marker)
        .unwrap_or_else(|_| panic!("the plugin did not run, stderr:\n{stderr}"));
    let request = String::from_utf8_lossy(&request);
    assert!(request.contains("Screen.slots.1"), "no nested slot");
    assert!(
        !request.contains("nested-members"),
        "the key reached the plugin as an option"
    );
}

/// The key of the TypeScript emit's table has no effect: the build writes the
/// same module with and without it and draws no diagnostic about the key.
#[test]
fn the_key_on_the_typescript_table_has_no_effect() {
    let dir = TempDir::new("key-typescript");
    let root = unit_with_manifest(
        dir.path(),
        "\n[backend.typescript]\nnested-members = true\n",
    );
    let out = dir.path().join("out");
    let (code, _, stderr) = build(&root, &out, "typescript");
    assert_eq!(code, 0, "stderr:\n{stderr}");
    assert!(!stderr.contains("nested-members"), "stderr:\n{stderr}");
    let plain = dir.path().join("plain");
    let (code, _, stderr) = build(&fixture("unit"), &plain, "typescript");
    assert_eq!(code, 0, "stderr:\n{stderr}");
    assert_eq!(
        std::fs::read_to_string(out.join("app.ts")).expect("the module with the key"),
        std::fs::read_to_string(plain.join("app.ts")).expect("the module without it"),
    );
}

/// The key of an in-tree emit's table is accepted without a diagnostic: the
/// Rust emit, which generates nested members, builds the unit and draws
/// nothing about the key.
#[test]
fn the_key_on_an_in_tree_emit_that_generates_nested_members_draws_nothing() {
    let dir = TempDir::new("key-rust");
    let root = fixture_with_the_key_for_rust("unit", dir.path());
    let out = dir.path().join("out");
    let (code, _, stderr) = build(&root, &out, "rust");
    assert_eq!(code, 0, "stderr:\n{stderr}");
    assert!(!stderr.contains("nested-members"), "stderr:\n{stderr}");
}

/// RIDL-168 belongs to `--emit rust` and `--emit typescript`. The nested
/// interface of the `streamed` unit has a stream member and an upload, and the
/// Rust emitter skips the one of the `skipped` unit: each unit builds with
/// `--emit codegen-request`, and with a plugin whose table sets the key, also
/// one for the language `rust`, and no build raises it.
#[cfg(unix)]
#[test]
fn ridl_168_is_not_raised_for_the_codegen_request_or_a_plugin() {
    for unit in ["streamed", "skipped"] {
        let out = TempDir::new("no-168-request");
        let (code, _, stderr) = build(&fixture(unit), out.path(), "codegen-request");
        assert_eq!(code, 0, "{unit}: stderr:\n{stderr}");
        assert!(!stderr.contains("RIDL-168"), "{unit}: stderr:\n{stderr}");
        assert!(!holds_nothing(out.path()), "{unit}: no request is written");

        for language in ["probe", "rust"] {
            let dir = TempDir::new("no-168-plugin");
            let marker = dir.path().join("ran");
            let script = probe_plugin(dir.path(), language, &marker);
            let root = if language == "rust" {
                fixture_with_the_key_for_rust(unit, dir.path())
            } else {
                fixture_with_manifest(
                    unit,
                    dir.path(),
                    "\n[backend.probe]\nnested-members = true\n",
                )
            };
            let out = dir.path().join("out");
            let (code, _, stderr) = ridl(&[
                "build".as_ref(),
                root.as_os_str(),
                "--out-dir".as_ref(),
                out.as_os_str(),
                "--emit".as_ref(),
                "codegen-model".as_ref(),
                "--plugin".as_ref(),
                format!("{language}={}", script.display()).as_ref(),
            ]);
            assert_eq!(code, 0, "{unit}, {language}: stderr:\n{stderr}");
            assert!(
                !stderr.contains("RIDL-168"),
                "{unit}, {language}: stderr:\n{stderr}"
            );
            assert!(
                marker.exists(),
                "{unit}, {language}: the plugin did not run"
            );
        }
    }
}

/// The codegen request of a nested unit is written, with the nested slots.
#[test]
fn build_writes_the_codegen_request_of_a_nested_unit() {
    let out = TempDir::new("codegen-request");
    let (code, _, stderr) = build(&fixture("unit"), out.path(), "codegen-request");
    assert_eq!(code, 0, "stderr:\n{stderr}");
    assert!(!stderr.contains("RIDL-167"), "{stderr}");
    let entry = std::fs::read_dir(out.path())
        .expect("the output directory")
        .map(|entry| entry.expect("an entry").path())
        .find(|path| path.to_string_lossy().contains("codegen"))
        .expect("a codegen request file");
    let json = std::fs::read_to_string(entry).expect("the codegen request");
    assert!(json.contains("\"ridl.codegen.v1\""), "{json}");
    assert!(json.contains("\"nested\""), "{json}");
    for index in 0..2 {
        assert!(json.contains(&format!("Screen.slots.{index}")), "{json}");
    }
}

/// The rsdl lowering accepts a system whose service lists an interface that
/// nests: `ridl check` of it passes.
#[test]
fn check_accepts_a_system_whose_service_nests() {
    let (code, _, stderr) = ridl(&["check".as_ref(), fixture("system").as_os_str()]);
    assert_eq!(code, 0, "stderr:\n{stderr}");
    assert!(!stderr.contains("RIDL-167"), "stderr:\n{stderr}");
}

/// A system whose service lists an interface that nests is built with an IR
/// dump and with the Rust emit, and the attach table of the component that
/// offers the service lists each instance of the nested member. The
/// deployment descriptor emit writes its descriptor.
#[test]
fn build_writes_a_system_whose_service_nests() {
    let out = TempDir::new("system");
    let (code, _, stderr) = build(&fixture("system"), &out.path().join("ir"), "ir-json");
    assert_eq!(code, 0, "stderr:\n{stderr}");
    let rust = out.path().join("rust");
    let (code, _, stderr) = build(&fixture("system"), &rust, "rust");
    assert_eq!(code, 0, "stderr:\n{stderr}");
    let instances =
        std::fs::read_to_string(rust.join("__ridl_instances.rs")).expect("the instances module");
    // The formatter puts a comma after the last argument of a turbofish it breaks.
    let flat = instances
        .split_whitespace()
        .collect::<String>()
        .replace(",>", ">");
    assert_eq!(
        flat.matches("InterfaceUse::instance::<crate::app::Screen>")
            .count(),
        2,
        "{instances}"
    );
    assert_eq!(
        flat.matches("InterfaceUse::of::<crate::app::Screen>")
            .count(),
        1,
        "{instances}"
    );
    let written = out.path().join("deployment");
    let (code, _, stderr) = ridl(&[
        "build".as_ref(),
        fixture("system").as_os_str(),
        "--out-dir".as_ref(),
        written.as_os_str(),
        "--emit".as_ref(),
        "deployment".as_ref(),
        "--deployment".as_ref(),
        "Bench".as_ref(),
    ]);
    assert_eq!(code, 0, "stderr:\n{stderr}");
    assert!(
        written.join("app.bench.deployment.binfb").exists(),
        "the build wrote no descriptor"
    );
}

/// `--emit typescript` of a system whose service lists an interface that
/// nests writes its files.
#[test]
fn build_writes_typescript_for_a_system_whose_service_nests() {
    let out = TempDir::new("system-typescript");
    let (code, _, stderr) = build(&fixture("system"), out.path(), "typescript");
    assert_eq!(code, 0, "stderr:\n{stderr}");
    assert!(!stderr.contains("RIDL-167"), "{stderr}");
    assert!(out.path().join("app.ts").exists(), "the domain module");
}

/// `ridl diff` lowers a system whose service lists an interface that nests:
/// the system compared with itself is identical.
#[test]
fn diff_compares_a_system_whose_service_nests() {
    let (code, stdout, stderr) = ridl(&[
        "diff".as_ref(),
        fixture("system").as_os_str(),
        fixture("system").as_os_str(),
    ]);
    assert_eq!(code, 0, "stderr:\n{stderr}");
    assert!(stdout.contains("identical"), "stdout:\n{stdout}");
}

#[test]
fn ridl_166_cross_unit_nested_member() {
    let (code, _, stderr) = ridl(&["check".as_ref(), fixture("cross").as_os_str()]);
    assert_eq!(code, 1, "stderr:\n{stderr}");
    assert!(stderr.contains("RIDL-166"), "stderr:\n{stderr}");
    assert!(stderr.contains("screen.ridl:6"), "stderr:\n{stderr}");
}

/// `ridl baseline` reads a nested member: the refusal is the build's.
#[test]
fn baseline_reads_a_nested_member() {
    let dir = TempDir::new("baseline");
    let root = copy_fixture("unit", dir.path());
    let (code, _, stderr) = ridl(&["lock".as_ref(), root.as_os_str()]);
    assert_eq!(code, 0, "lock, stderr:\n{stderr}");
    let out = dir.path().join("baseline");
    let (code, _, stderr) = ridl(&[
        "baseline".as_ref(),
        root.as_os_str(),
        "--out".as_ref(),
        out.as_os_str(),
    ]);
    assert_eq!(code, 0, "baseline, stderr:\n{stderr}");
}

/// A nested member of an inline service body, which names an interface with a
/// stream member and an interface of another package. The Rust emit generates
/// the member, stream member included. The TypeScript emit without `codec =
/// true` writes no codec module, so it draws no refusal, and a build that asks
/// for both emits succeeds.
#[test]
fn ridl_168_for_a_nested_member_of_an_inline_service_body() {
    let out = TempDir::new("inline-service");
    let fixture = fixture("inline-service");

    let dir = out.path().join("typescript");
    let (code, _, stderr) = build(&fixture, &dir, "typescript");
    assert_eq!(code, 0, "stderr:\n{stderr}");
    assert!(!stderr.contains("RIDL-168"), "{stderr}");
    assert!(dir.join("app.ts").exists(), "the domain module");

    let dir = out.path().join("rust");
    let (code, _, stderr) = build(&fixture, &dir, "rust");
    assert_eq!(code, 0, "stderr:\n{stderr}");
    assert!(!stderr.contains("RIDL-168"), "{stderr}");
    assert!(dir.join("app.rs").exists(), "the generated crate");

    let dir = out.path().join("both");
    let (code, _, stderr) = ridl(&[
        "build".as_ref(),
        fixture.as_os_str(),
        "--out-dir".as_ref(),
        dir.as_os_str(),
        "--emit".as_ref(),
        "rust".as_ref(),
        "--emit".as_ref(),
        "typescript".as_ref(),
    ]);
    assert_eq!(code, 0, "stderr:\n{stderr}");
    assert!(!stderr.contains("RIDL-168"), "{stderr}");
}

/// The codec option writes the codec module of a unit whose nested interface
/// has a stream member and an upload, and the module holds their entries.
#[test]
fn a_stream_member_of_a_nested_interface_builds_with_the_codec_option() {
    let copies = TempDir::new("streamed-codec");
    let root = copy_fixture("streamed", copies.path());
    let manifest = root.join("ridl.toml");
    let mut text = std::fs::read_to_string(&manifest).expect("read the manifest");
    text.push_str("\n[backend.typescript]\ncodec = true\n");
    std::fs::write(&manifest, text).expect("write the manifest");
    let dir = copies.path().join("out");
    let (code, _, stderr) = ridl(&[
        "build".as_ref(),
        root.as_os_str(),
        "--out-dir".as_ref(),
        dir.as_os_str(),
        "--emit".as_ref(),
        "typescript".as_ref(),
        "--emit".as_ref(),
        "flatbuffers".as_ref(),
    ]);
    assert_eq!(code, 0, "stderr:\n{stderr}");
    let codec = std::fs::read_to_string(dir.join("app.codec.ts")).expect("the codec module");
    assert!(codec.contains("kind: \"nested\""), "{codec}");
    assert!(codec.contains(".queryStream("), "{codec}");
    assert!(codec.contains(".commandStream("), "{codec}");
    // `Screen` has no stream member of its own: its `bind` asks for
    // `StreamCaller` because of the views of its nested members.
    assert!(
        codec.contains("static bind<P extends $rt.StreamCaller & $rt.SignalReader>(port: P, codec: $rt.Codec): ScreenClient"),
        "{codec}"
    );
}

/// The TypeScript output of a unit whose inline service body nests an interface
/// of another package builds with the codec option too: the codec module holds
/// the client class of the service and the entry of each nested member.
#[test]
fn an_inline_service_body_builds_with_the_codec_option() {
    let copies = TempDir::new("inline-service-codec");
    let root = copy_fixture("inline-service", copies.path());
    let manifest = root.join("ridl.toml");
    let mut text = std::fs::read_to_string(&manifest).expect("read the manifest");
    text.push_str("\n[backend.typescript]\ncodec = true\n");
    std::fs::write(&manifest, text).expect("write the manifest");
    let dir = copies.path().join("out");
    let (code, _, stderr) = ridl(&[
        "build".as_ref(),
        root.as_os_str(),
        "--out-dir".as_ref(),
        dir.as_os_str(),
        "--emit".as_ref(),
        "typescript".as_ref(),
        "--emit".as_ref(),
        "flatbuffers".as_ref(),
    ]);
    assert_eq!(code, 0, "stderr:\n{stderr}");
    let codec = std::fs::read_to_string(dir.join("app.codec.ts")).expect("the codec module");
    assert!(codec.contains("export class PanelClient {"), "{codec}");
    assert!(codec.contains("table: app_parts_codec.Gauge }"), "{codec}");
}

/// An inline service body that nests an interface of another package draws
/// RIDL-168 with the codec option when that package gets no codec module (the
/// interface has no member), as a named interface does.
#[test]
fn ridl_168_for_an_inline_service_body_and_a_package_without_a_codec_module() {
    let copies = TempDir::new("inline-service-no-codec-module");
    let root = copy_fixture("inline-service", copies.path());
    std::fs::write(
        root.join("parts/gauge.ridl"),
        "package app.parts\n\ninterface Gauge {}\n",
    )
    .expect("write the interface with no member");
    let manifest = root.join("ridl.toml");
    let mut text = std::fs::read_to_string(&manifest).expect("read the manifest");
    text.push_str("\n[backend.typescript]\ncodec = true\n");
    std::fs::write(&manifest, text).expect("write the manifest");
    let dir = copies.path().join("out");
    let (code, _, stderr) = build(&root, &dir, "typescript");
    assert_eq!(code, 1, "stderr:\n{stderr}");
    assert_eq!(stderr.matches("RIDL-168").count(), 1, "stderr:\n{stderr}");
    assert!(
        stderr.contains(
            "`app.Panel.gauge` nests `app.parts.Gauge`, which package `app.parts` declares"
        ),
        "{stderr}"
    );
    assert!(holds_nothing(&dir), "the build wrote a file");
}

/// A package that holds an inline service and a declared interface that both
/// nest a streaming interface builds for the `typescript` emit and the `rust`
/// emit.
#[test]
fn a_package_with_an_inline_service_and_a_declared_interface_builds() {
    let out = TempDir::new("inline-and-declared");
    let dir = out.path().join("typescript");
    let (code, _, stderr) = build(&fixture("inline-and-declared"), &dir, "typescript");
    assert_eq!(code, 0, "stderr:\n{stderr}");
    assert!(!stderr.contains("RIDL-168"), "{stderr}");
    assert!(dir.join("app.ts").exists(), "the domain module");

    let dir = out.path().join("rust");
    let (code, _, stderr) = build(&fixture("inline-and-declared"), &dir, "rust");
    assert_eq!(code, 0, "stderr:\n{stderr}");
    assert!(!stderr.contains("RIDL-168"), "{stderr}");

    let dir = out.path().join("both");
    let (code, _, stderr) = ridl(&[
        "build".as_ref(),
        fixture("inline-and-declared").as_os_str(),
        "--out-dir".as_ref(),
        dir.as_os_str(),
        "--emit".as_ref(),
        "rust".as_ref(),
        "--emit".as_ref(),
        "typescript".as_ref(),
    ]);
    assert_eq!(code, 0, "stderr:\n{stderr}");
    assert!(dir.join("app.ts").exists() && dir.join("app.rs").exists());
}

/// RIDL-167 covers a nested member of an inline service body, as it covers
/// one of a declared interface.
#[cfg(unix)]
#[test]
fn ridl_167_refuses_a_nested_member_of_an_inline_service_body() {
    let dir = TempDir::new("inline-service-167");
    let marker = dir.path().join("ran");
    let script = probe_plugin(dir.path(), "probe", &marker);
    let out = dir.path().join("out");
    let (code, _, stderr) = ridl(&[
        "build".as_ref(),
        fixture("inline-service").as_os_str(),
        "--out-dir".as_ref(),
        out.as_os_str(),
        "--plugin".as_ref(),
        format!("probe={}", script.display()).as_ref(),
    ]);
    assert_eq!(code, 1, "stderr:\n{stderr}");
    assert_eq!(stderr.matches("RIDL-167").count(), 2, "stderr:\n{stderr}");
    assert!(stderr.contains("`app.Panel.cells` nests"), "{stderr}");
    assert!(stderr.contains("`app.Panel.gauge` nests"), "{stderr}");
    assert!(!marker.exists(), "the plugin ran");
    assert!(holds_nothing(&out), "the build wrote a file");
}

/// The Rust skip refusal covers a nested member of an inline service body,
/// and the `typescript` build of the same unit is not refused.
#[test]
fn ridl_168_refuses_a_skipped_interface_nested_by_an_inline_service_body() {
    let out = TempDir::new("inline-skipped");
    let dir = out.path().join("rust");
    let (code, _, stderr) = build(&fixture("inline-skipped"), &dir, "rust");
    assert_eq!(code, 1, "stderr:\n{stderr}");
    assert_eq!(stderr.matches("RIDL-168").count(), 1, "stderr:\n{stderr}");
    assert!(
        stderr.contains("`app.Panel.slots` nests `app.parts.Widget`, which the Rust emitter skips"),
        "{stderr}"
    );
    assert!(holds_nothing(&dir), "the build wrote a file");

    let dir = out.path().join("typescript");
    let (code, _, stderr) = build(&fixture("inline-skipped"), &dir, "typescript");
    assert_eq!(code, 0, "stderr:\n{stderr}");
}
