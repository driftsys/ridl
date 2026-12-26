//! The codec module `<base>.codec.ts` that `generate_codec` writes from the
//! codegen model: the snapshot of cabin's module, the completeness of its
//! functions and member tables against the model, and its refusals.

use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

use ridl_backend_ts::{
    GenerateError, OtherPackage, generate_codec, generate_codec_with, has_codec_module,
};
use ridl_ir::codegen::{self, v1};
use ridl_ir::v2;

/// The model of `examples/cabin`'s `veh.cabin` package, lowered as the
/// workspace compile hands it to a backend.
fn cabin_model() -> v1::Model {
    let mut db = ridl_core::RidlDatabase::default();
    let entry = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../examples/cabin");
    let output = ridlc::compile_workspace(&mut db, &entry)
        .unwrap_or_else(|error| panic!("load {}: {error}", entry.display()));
    // TYPL-406 (`missing-docs`) is the one diagnostic the example may draw.
    assert!(
        output
            .diagnostics
            .iter()
            .all(|diagnostic| diagnostic.code.as_str() == "TYPL-406"),
        "examples/cabin must compile with no diagnostic, got: {:?}",
        output.diagnostics,
    );
    let package = output
        .checked
        .iter()
        .find(|checked| checked.ir.name == "veh.cabin")
        .expect("examples/cabin declares veh.cabin")
        .ir
        .clone();
    codegen::lower(&package, &[])
}

/// The package of a fixture of the Rust backend's tests, compiled as one file.
fn rust_fixture(file_name: &str) -> v2::Package {
    let path = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../ridl-backend-rust/tests/fixtures")
        .join(file_name);
    let text = std::fs::read_to_string(&path)
        .unwrap_or_else(|error| panic!("read {}: {error}", path.display()));
    let output = ridlc::compile(&path.display().to_string(), &text);
    assert!(
        output
            .diagnostics
            .iter()
            .all(|diagnostic| diagnostic.severity != ridl_core::diag::Severity::Error),
        "{} must compile with no error, got: {:?}",
        path.display(),
        output.diagnostics,
    );
    output.package
}

fn refusal(model: &v1::Model) -> String {
    match generate_codec(model, "base") {
        Ok(Some(generated)) => panic!("the model must be refused, got:\n{}", generated.source),
        Ok(None) => panic!("the model must be refused, got no file"),
        Err(GenerateError::Unrepresentable(message)) => message,
    }
}

/// The source of the codec module of `model`, which must generate one.
fn module(model: &v1::Model, base: &str) -> String {
    generate_codec(model, base)
        .expect("the codec module generates")
        .expect("the package has a payload type")
        .source
}

#[test]
fn the_cabin_codec_module() {
    insta::assert_snapshot!("cabin", module(&cabin_model(), "veh.cabin"));
}

#[test]
fn codec_barrel_imports_keep_domain_modules_distinct() {
    let mut db = ridl_core::RidlDatabase::default();
    let entry = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/codec-single");
    let output = ridlc::compile_workspace(&mut db, &entry).expect("load the single fixture");
    assert!(
        output
            .diagnostics
            .iter()
            .all(|diagnostic| diagnostic.severity != ridl_core::diag::Severity::Error),
        "the fixture must compile with no error, got: {:?}",
        output.diagnostics,
    );
    let package = &output
        .checked
        .iter()
        .find(|checked| checked.ir.name == "single")
        .expect("the fixture declares single")
        .ir;
    let source = module(&codegen::lower(package, &[&output.std_ir]), "single");
    assert!(
        source.contains("import * as fb from \"./flatc_out/single.js\";"),
        "the single-component barrel must be under flatc_out/:\n{source}"
    );
    assert!(
        source.contains("`-o` is the flatc_out\n// subdirectory of this file's directory."),
        "the comment must name the flatc_out directory:\n{source}"
    );
    assert!(
        source.contains("import type * as t from \"./single.js\";"),
        "the domain module must stay beside the codec module:\n{source}"
    );

    let source = module(&common_model(), "veh.common");
    assert!(
        source.contains("import * as fb from \"./veh/common.js\";"),
        "the two-component barrel path must stay unchanged:\n{source}"
    );
    assert!(
        source.contains("`-o` is the directory\n// of this file."),
        "the two-component comment must name the directory of the module:\n{source}"
    );
    assert!(
        source.contains("import * as t from \"./veh.common.js\";"),
        "the two-component domain path must stay unchanged:\n{source}"
    );
}

/// The names `<prefix><Name>(` of the functions the source exports.
fn exported_functions(source: &str, prefix: &str) -> BTreeSet<String> {
    let start = format!("export function {prefix}");
    source
        .lines()
        .filter_map(|line| line.strip_prefix(&start))
        .map(|rest| rest.split('(').next().unwrap_or_default().to_string())
        .collect()
}

fn assert_complete(label: &str, model: &v1::Model, source: &str) {
    let roots: BTreeSet<String> = model
        .flatbuffers
        .as_ref()
        .expect("the model carries a FlatBuffers projection")
        .roots
        .iter()
        .filter(|root| matches!(root.bound, Some(v1::fb_root::Bound::MaxSize(_))))
        .filter_map(|root| match root.tuple {
            Some(tuple) => Some(
                model.tuples[tuple as usize]
                    .name
                    .as_ref()
                    .expect("an induced tuple has a name")
                    .rust
                    .clone(),
            ),
            None => {
                let declaration = &model.declarations[root.declaration as usize];
                // An internal root has no codec: `<base>.ts` does not export it.
                (declaration.visibility() != v1::Visibility::Internal).then(|| {
                    declaration
                        .name
                        .as_ref()
                        .expect("a declaration has a name")
                        .declared
                        .clone()
                })
            }
        })
        .collect();
    assert!(!roots.is_empty(), "{label}: the model has bounded roots");
    assert_eq!(
        exported_functions(source, "encode"),
        roots,
        "{label}: encode"
    );
    assert_eq!(
        exported_functions(source, "decode"),
        roots,
        "{label}: decode"
    );
    // The bounded roots by declaration index and by tuple index.
    let projection = model.flatbuffers.as_ref().expect("a projection");
    let bounded = |root: &v1::FbRoot| matches!(root.bound, Some(v1::fb_root::Bound::MaxSize(_)));
    let declaration_bounded = |index: u32| {
        projection
            .roots
            .iter()
            .any(|root| root.tuple.is_none() && root.declaration == index && bounded(root))
    };
    let tuple_bounded = |index: u32| {
        projection
            .roots
            .iter()
            .any(|root| root.tuple == Some(index) && bounded(root))
    };
    // The `codec<Name>` constant of a role, or the qualified name of a
    // payload type with no finite bound, computed from the model the way the
    // record states it.
    let constant = |payload: Option<&v1::Payload>, tuple: Option<&v1::TupleRef>| {
        if let Some(reference) = payload.and_then(|payload| payload.r#type.as_ref()) {
            if reference.foreign {
                let foreign = &model.foreign[reference.index as usize];
                let name = &foreign
                    .declaration
                    .as_ref()
                    .expect("declared")
                    .name
                    .as_ref()
                    .expect("named")
                    .declared;
                return if payload.expect("a payload").flatbuffers_max_size.is_some() {
                    Ok(format!(
                        "codec{}{name}",
                        ridl_ir::name::pascal_case(&foreign.package.replace('.', "_"))
                    ))
                } else {
                    Err(format!("{}.{name}", foreign.package))
                };
            }
            let name = &model.declarations[reference.index as usize]
                .name
                .as_ref()
                .expect("named")
                .declared;
            return if declaration_bounded(reference.index) {
                Ok(format!("codec{name}"))
            } else {
                Err(format!("{}.{name}", reference.package))
            };
        }
        let tuple = tuple.expect("a named payload or a tuple");
        let name = &model.tuples[tuple.index as usize]
            .name
            .as_ref()
            .expect("named")
            .rust;
        if tuple_bounded(tuple.index) {
            Ok(format!("codec{name}"))
        } else {
            Err(format!(
                "{}.{name}",
                model.scope.as_ref().expect("a scope").package
            ))
        }
    };
    for interface in &model.interfaces {
        let Some(v1::interface::Identity::Declared(_)) = interface.identity else {
            continue;
        };
        for slot in &interface.slots {
            let Some(v1::interaction_slot::Occupant::Interaction(interaction)) = &slot.occupant
            else {
                continue;
            };
            let kind = match interaction.kind() {
                v1::Kind::Signal => "signal",
                v1::Kind::Event => "event",
                v1::Kind::Command => "command",
                v1::Kind::Query => "query",
                v1::Kind::Fixed => "fixed",
                v1::Kind::Unspecified => panic!("{label}: an interaction has a kind"),
            };
            use v1::interaction::Shape;
            let roles: Vec<(&str, Result<String, String>)> = match &interaction.shape {
                Some(Shape::Signal(signal)) => {
                    vec![("payload", constant(signal.payload.as_ref(), None))]
                }
                Some(Shape::Event(event)) => {
                    vec![("payload", constant(event.payload.as_ref(), None))]
                }
                Some(Shape::Fixed(fixed)) => {
                    vec![("payload", constant(fixed.named.as_ref(), None))]
                }
                Some(Shape::Command(command)) => vec![(
                    "request",
                    constant(command.request.as_ref(), command.request_tuple.as_ref()),
                )],
                Some(Shape::Query(query)) => {
                    let mut roles = vec![(
                        "request",
                        constant(query.request.as_ref(), query.request_tuple.as_ref()),
                    )];
                    let fallible = matches!(
                        query.reply.as_ref().and_then(|reply| reply.kind.as_ref()),
                        Some(v1::reply::Kind::Fallible(_))
                    );
                    // A fallible `T | E` reply has no reply role.
                    if query.reply_payload.is_some() || query.reply_tuple.is_some() || !fallible {
                        roles.push((
                            "reply",
                            constant(query.reply_payload.as_ref(), query.reply_tuple.as_ref()),
                        ));
                    }
                    roles
                }
                None => panic!("{label}: an interaction has a shape"),
            };
            let name = &interaction.name.as_ref().expect("named").declared;
            let entry = format!(
                "  {name}: {{ iface: {}, ord: {}, kind: \"{kind}\"",
                interface.number, slot.ordinal
            );
            let unbounded = roles
                .iter()
                .find_map(|(_, constant)| constant.as_ref().err());
            match unbounded {
                Some(qualified) => {
                    let line = format!(
                        "  // {name} has no entry: {qualified} has no finite FlatBuffers bound\n"
                    );
                    assert!(source.contains(&line), "{label}: no `{line}` in:\n{source}");
                    assert!(
                        !source.contains(&entry),
                        "{label}: an entry for `{name}` in:\n{source}"
                    );
                }
                None => {
                    let mut roles: Vec<String> = roles
                        .iter()
                        .map(|(role, constant)| {
                            format!("{role}: {}", constant.as_ref().expect("bounded"))
                        })
                        .collect();
                    if let Some(limit) = interaction.limit {
                        roles.push(format!("limit: {limit}"));
                    }
                    let line = format!("{entry}, {} }},\n", roles.join(", "));
                    assert!(source.contains(&line), "{label}: no `{line}` in:\n{source}");
                }
            }
        }
    }
    assert!(!source.contains("field_1"), "{label}: a positional name");
}

#[test]
fn every_bounded_root_has_a_codec_and_every_live_interaction_an_entry() {
    let model = cabin_model();
    let source = module(&model, "veh.cabin");
    assert_complete("examples/cabin", &model, &source);
}

#[test]
fn a_model_without_a_catalog_hash_is_refused() {
    let mut model = cabin_model();
    model.catalog.as_mut().expect("a catalog").hash.clear();
    assert_eq!(
        refusal(&model),
        "malformed codegen model: `Catalog.hash` is 0 bytes, not 32"
    );
}

#[test]
fn a_tuple_collision_is_refused() {
    let mut model = cabin_model();
    model.tuple_collisions.push(v1::TupleCollision {
        name: "Pair".to_string(),
        first_fields: vec!["a".to_string()],
        second_fields: vec!["b".to_string()],
    });
    assert_eq!(
        refusal(&model),
        "the induced tuple `Pair` has two shapes, (a) and (b); the codec module cannot name both"
    );
}

#[test]
fn an_induced_tuple_named_as_a_declaration_is_refused() {
    let mut model = codegen::lower(&rust_fixture("induced_params.ridl"), &[]);
    let interfaces = model.interfaces.clone();
    let is_both = |path: &v1::InteractionPath| {
        let slot = &interfaces[path.interface as usize].slots[path.slot as usize];
        matches!(
            &slot.occupant,
            Some(v1::interaction_slot::Occupant::Interaction(interaction))
                if interaction.name.as_ref().is_some_and(|name| name.declared == "both")
        )
    };
    let tuple = model
        .tuples
        .iter_mut()
        .find(|tuple| {
            matches!(
                &tuple.origin,
                Some(v1::induced_tuple::Origin::Interaction(path)) if is_both(path)
            )
        })
        .expect("`Pump.both` induces a tuple");
    tuple.name.as_mut().expect("named").rust = "Level".to_string();
    assert_eq!(
        refusal(&model),
        "`Level` is both a declaration of the package and the induced tuple of `Pump.both`"
    );
}

/// The declaration of `model` named `name`.
fn declaration<'a>(model: &'a mut v1::Model, name: &str) -> &'a mut v1::Declaration {
    model
        .declarations
        .iter_mut()
        .find(|declaration| {
            declaration
                .name
                .as_ref()
                .is_some_and(|n| n.declared == name)
        })
        .unwrap_or_else(|| panic!("the model declares `{name}`"))
}

/// The type of the field at `slot` of the struct `name` in `model`.
fn field<'a>(model: &'a mut v1::Model, name: &str, slot: usize) -> &'a mut v1::Type {
    let Some(v1::declaration::Kind::Struct(shape)) = &mut declaration(model, name).kind else {
        panic!("`{name}` is a struct");
    };
    let Some(v1::slot::Occupant::Field(field)) = &mut shape.slots[slot].occupant else {
        panic!("`{name}`'s slot {slot} is a field");
    };
    field.r#type.as_mut().expect("a typed field")
}

/// The type of the first field of the struct `name` in `model`.
fn first_field<'a>(model: &'a mut v1::Model, name: &str) -> &'a mut v1::Type {
    field(model, name, 0)
}

/// A stream is not a typl-surface kind; a field of one is refused.
#[test]
fn a_stream_field_is_refused() {
    let mut model = cabin_model();
    first_field(&mut model, "Warning").kind =
        Some(v1::r#type::Kind::Stream(v1::StreamType { element: None }));
    assert_eq!(
        refusal(&model),
        "`veh.cabin.Warning` reaches a stream, which the codec module does not convert yet"
    );
}

/// The fixture's `common.typl` is the corpus's `veh.common` package, unchanged.
#[test]
fn the_codec_fixture_copies_the_corpus_common_typl() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"));
    let fixture = std::fs::read(root.join("tests/fixtures/codec/common.typl")).expect("read");
    let corpus = std::fs::read(root.join("../ridlc/tests/corpus/veh-cluster/common/common.typl"))
        .expect("read");
    assert!(
        fixture == corpus,
        "the fixture's common.typl differs from the corpus's"
    );
}

/// The three members that carry the largest payloads of the fixture fit the
/// default ceiling of their kind (ADR-0030): a signal and an event carry at
/// most 3,840 bytes in FlatBuffers, the encoding the fixture enables. A
/// manifest error would skip the size pass, so one fails the test too.
#[test]
fn the_codec_fixture_fits_the_default_ceilings() {
    let copy = tempfile::tempdir().expect("a temp dir");
    let fixture = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/codec");
    for entry in std::fs::read_dir(&fixture).expect("read the fixture") {
        let entry = entry.expect("read a fixture file");
        std::fs::copy(entry.path(), copy.path().join(entry.file_name())).expect("copy a file");
    }
    let manifest = copy.path().join("ridl.toml");
    let text = std::fs::read_to_string(&manifest).expect("read the manifest");
    std::fs::write(
        &manifest,
        format!(
            "{text}\n[limits.kind]\nsignal = 3840\nevent = 3840\ncommand = 16128\nquery = 16128\n"
        ),
    )
    .expect("write the manifest");
    let diagnostics = ridlc::run_check(copy.path(), ridl_core::Frozen::No)
        .expect("the fixture checks")
        .diagnostics;
    let sized: Vec<_> = diagnostics
        .iter()
        .filter(|diagnostic| {
            diagnostic.code.as_str() == "RIDL-151" || diagnostic.code.as_str().starts_with("MANI-")
        })
        .map(|diagnostic| diagnostic.message.clone())
        .collect();
    assert!(sized.is_empty(), "{sized:#?}");
}

/// The model of the fixture `tests/fixtures/codec`, package `veh.common`,
/// lowered with the workspace's `ridl.std` as the one other package, so the
/// foreign `ridl.std.Label`, `Name`, `Message` and `Timestamp` resolve.
fn common_model() -> v1::Model {
    let mut db = ridl_core::RidlDatabase::default();
    let entry = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/codec");
    let output = ridlc::compile_workspace(&mut db, &entry)
        .unwrap_or_else(|error| panic!("load {}: {error}", entry.display()));
    // TYPL-406 (`missing-docs`), RIDL-406 (an info on `SensorReading.timestamp`)
    // and RIDL-414 (an info on the cohesion of `Sensors`) are the diagnostics
    // the fixture draws.
    assert!(
        output.diagnostics.iter().all(|diagnostic| matches!(
            diagnostic.code.as_str(),
            "TYPL-406" | "RIDL-406" | "RIDL-414"
        )),
        "the fixture must compile with no error, got: {:?}",
        output.diagnostics,
    );
    let package = output
        .checked
        .iter()
        .find(|checked| checked.ir.name == "veh.common")
        .expect("the fixture declares veh.common")
        .ir
        .clone();
    codegen::lower(&package, &[&output.std_ir])
}

/// The `InducedName.rust` of the induced tuple of `Sensors.<member>` with the
/// path segment `segment` (`Params` or `Reply`).
fn induced_name(model: &v1::Model, member: &str, segment: &str) -> String {
    let interface = model
        .interfaces
        .iter()
        .position(|interface| {
            matches!(&interface.identity, Some(v1::interface::Identity::Declared(name)) if name.declared == "Sensors")
        })
        .expect("Sensors");
    let slot = model.interfaces[interface]
        .slots
        .iter()
        .position(|slot| {
            matches!(&slot.occupant, Some(v1::interaction_slot::Occupant::Interaction(interaction))
                if interaction.name.as_ref().is_some_and(|name| name.declared == member))
        })
        .expect("the member");
    model
        .tuples
        .iter()
        .find(|tuple| {
            matches!(&tuple.origin, Some(v1::induced_tuple::Origin::Interaction(path))
                if path.interface as usize == interface && path.slot as usize == slot && path.segments == [segment])
        })
        .and_then(|tuple| tuple.name.as_ref())
        .map(|name| name.rust.clone())
        .expect("the induced tuple")
}

#[test]
fn the_common_codec_module() {
    let model = common_model();
    let source = module(&model, "veh.common");
    insta::assert_snapshot!("common", source);
    // The union packs by the arm's declared name and the `flatc` member.
    assert!(
        source.contains("switch (value.kind) {\n    case \"ok\":"),
        "{source}"
    );
    assert!(
        source.contains(
            "return new fb.SensorResultT(fb.SensorResultUnion.err, packSensorFault(value.value));"
        ),
        "{source}"
    );
    assert!(source.contains("case fb.SensorResultUnion.ok:\n      return { kind: \"ok\", value: unpackSensorReading(object.value as fb.SensorReadingT) };"), "{source}");
    // The `kind` is the declared arm name; the `flatc` member is its snake case.
    assert!(
        source.contains(
            "    case \"errFault\":\n      return new fb.OutcomeT(fb.OutcomeUnion.err_fault, \
             packSensorFault(value.value));"
        ),
        "{source}"
    );
    assert!(
        source.contains("case fb.OutcomeUnion.ok_reading:\n      return { kind: \"okReading\", "),
        "{source}"
    );
    // The tuple is positional on the `flatc` side and named on the plain side.
    assert!(
        source.contains("tuple.field1 = value.min;\n  tuple.field2 = value.max;"),
        "{source}"
    );
    assert!(
        source.contains("return { min: t.makeSpeedUnchecked(object.field1), max: t.makeSpeedUnchecked(object.field2) };"),
        "{source}"
    );
    // The array, the map and the optional field.
    assert!(
        source.contains("object.readings = [...value.readings];"),
        "{source}"
    );
    assert!(
        source
            .contains("readings: object.readings.map((element) => t.makeSpeedUnchecked(element)),"),
        "{source}"
    );
    assert!(source.contains("object.meta = value.meta.map(([key, value]) => { const entry = new fb.SensorBoundsMetaEntryT(); entry.key = $rt.checkWellFormed(key, \"veh.common.SensorBounds.meta.key\"); entry.value = $rt.checkWellFormed(value, \"veh.common.SensorBounds.meta.value\"); return entry; });"), "{source}");
    assert!(source.contains("meta: object.meta.map((entry) => [ridl_std.makeLabelUnchecked(entry.key as string), ridl_std.makeNameUnchecked(entry.value as string)] as const),"), "{source}");
    assert!(
        source.contains(
            "object.override = value.override === globalThis.undefined ? null : value.override;"
        ),
        "{source}"
    );
    assert!(
        source.contains(
            "if (object.override !== null) result.override = t.makeSpeedUnchecked(object.override);"
        ),
        "{source}"
    );
    // The required enum with no zero member reads as absent.
    assert!(source.contains("mode: object.mode === null ? absent(\"veh.common.Setting\", \"mode\") : unpackMode(object.mode),"), "{source}");
    // The induced tuples of the interactions are exported interfaces.
    let set_limit = induced_name(&model, "setLimit", "Params");
    assert!(
        source.contains(&format!(
            "export interface {set_limit} {{\n  limit: t.Speed;\n  actual: t.Speed;\n}}"
        )),
        "{source}"
    );
    let span = induced_name(&model, "span", "Reply");
    assert!(
        source.contains(&format!(
            "export function encode{span}(value: {span}): globalThis.Uint8Array"
        )),
        "{source}"
    );
    // The member table skips the retired ordinal.
    for line in [
        "latest: { iface: 1, ord: 1, kind: \"signal\", payload: codecSensorReading }",
        "result: { iface: 1, ord: 3, kind: \"event\", payload: codecSensorResult }",
        "bounds: { iface: 1, ord: 4, kind: \"event\", payload: codecBoundsSummary }",
        &format!("setLimit: {{ iface: 1, ord: 5, kind: \"command\", request: codec{set_limit} }}"),
        "profile: { iface: 1, ord: 6, kind: \"query\", request: codecRidlStdName, reply: codecDriverProfile }",
        &format!(
            "span: {{ iface: 1, ord: 7, kind: \"query\", request: codec{}, reply: codec{span} }}",
            induced_name(&model, "span", "Params")
        ),
        "setting: { iface: 1, ord: 8, kind: \"signal\", payload: codecSetting }",
    ] {
        assert!(source.contains(line), "no `{line}` in:\n{source}");
    }
    assert!(!source.contains("ord: 2,"), "{source}");
}

#[test]
fn every_bounded_root_of_the_fixture_has_a_codec_and_every_live_interaction_an_entry() {
    let model = common_model();
    let source = module(&model, "veh.common");
    assert_complete("tests/fixtures/codec", &model, &source);
    let model = codegen::lower(&rust_fixture("interaction_face.ridl"), &[]);
    let source = module(&model, "face.demo");
    assert_complete("interaction_face.ridl", &model, &source);
}

/// A foreign named scalar needs no converter: the field is a type assertion
/// to the type `<base>.ts` imports from the foreign module.
#[test]
fn a_foreign_named_scalar_converts_by_assertion() {
    let source = module(&common_model(), "veh.common");
    assert!(
        source.contains("import * as ridl_std from \"./ridl.std.js\";"),
        "{source}"
    );
    assert!(
        source.contains("name: ridl_std.makeNameUnchecked(object.name as string),"),
        "{source}"
    );
    assert!(
        source.contains("timestamp: ridl_std.makeTimestampUnchecked(object.timestamp),"),
        "{source}"
    );
}

/// A foreign payload type that is a named scalar is encoded by the foreign
/// package's own codec module.
#[test]
fn a_foreign_scalar_payload_uses_the_foreign_codec_module() {
    let source = module(&common_model(), "veh.common");
    assert!(
        source.contains("import * as ridl_std_codec from \"./ridl.std.codec.js\";"),
        "{source}"
    );
    assert!(source.contains("const codecRidlStdName: $rt.PayloadCodec<ridl_std.Name> = { type: \"ridl.std.Name\", encode: ridl_std_codec.encodeName, decode: ridl_std_codec.decodeName };"), "{source}");
}

/// Adds a foreign declaration `veh.other.Thing` of `kind` to `model` and
/// returns a resolved reference to it.
fn foreign_thing(model: &mut v1::Model, kind: v1::declaration::Kind) -> v1::TypeRef {
    let index = model.foreign.len() as u32;
    model.foreign.push(v1::ForeignDeclaration {
        package: "veh.other".to_string(),
        declaration: Some(v1::Declaration {
            name: Some(v1::Spellings {
                declared: "Thing".to_string(),
                snake: "thing".to_string(),
                camel: "Thing".to_string(),
                screaming: "THING".to_string(),
                pascal: "Thing".to_string(),
            }),
            visibility: v1::Visibility::Public as i32,
            kind: Some(kind),
            ..Default::default()
        }),
    });
    v1::TypeRef {
        reference: "veh.other.Thing".to_string(),
        resolved: true,
        package: "veh.other".to_string(),
        foreign: true,
        index,
        kind: v1::DeclKind::Unspecified as i32,
    }
}

/// A foreign struct, union or enum needs a converter of its own package,
/// which the module does not write yet: a field, an arm, an element and a
/// payload type of one are refused.
#[test]
fn a_foreign_struct_union_or_enum_is_refused() {
    use v1::declaration::Kind;
    let kinds = [
        ("struct", Kind::Struct(v1::Struct::default())),
        ("union", Kind::Union(v1::Union::default())),
        ("enum", Kind::Enum(v1::Enum::default())),
    ];
    for (word, kind) in kinds {
        let kind = || kind.clone();
        // A field.
        let mut model = common_model();
        let reference = foreign_thing(&mut model, kind());
        first_field(&mut model, "DriverProfile").kind = Some(v1::r#type::Kind::Named(reference));
        assert_eq!(
            refusal(&model),
            format!(
                "`veh.common.DriverProfile` reaches `veh.other.Thing`, a {word} of another package, which the codec module does not convert yet"
            )
        );
        // An arm.
        let mut model = common_model();
        let reference = foreign_thing(&mut model, kind());
        let Some(Kind::Union(union)) = &mut declaration(&mut model, "SensorResult").kind else {
            panic!("a union");
        };
        union.arms[1].r#type = Some(reference);
        assert_eq!(
            refusal(&model),
            format!(
                "`veh.common.SensorResult` reaches `veh.other.Thing`, a {word} of another package, which the codec module does not convert yet"
            )
        );
        // An element.
        let mut model = common_model();
        let reference = foreign_thing(&mut model, kind());
        let Some(v1::r#type::Kind::Array(array)) = &mut field(&mut model, "SensorBounds", 1).kind
        else {
            panic!("`SensorBounds.readings` is an array");
        };
        array.element.as_mut().expect("an element").kind = Some(v1::r#type::Kind::Named(reference));
        assert_eq!(
            refusal(&model),
            format!(
                "`veh.common.SensorBounds` reaches `veh.other.Thing`, a {word} of another package, which the codec module does not convert yet"
            )
        );
    }
}

/// A payload type of another package that is a struct is refused too.
#[test]
fn a_foreign_struct_payload_type_is_refused() {
    let mut model = common_model();
    let reference = foreign_thing(
        &mut model,
        v1::declaration::Kind::Struct(v1::Struct::default()),
    );
    let interface = model.interfaces.iter_mut().find(|interface| {
        matches!(&interface.identity, Some(v1::interface::Identity::Declared(name)) if name.declared == "Sensors")
    }).expect("Sensors");
    let Some(v1::interaction_slot::Occupant::Interaction(interaction)) =
        &mut interface.slots[0].occupant
    else {
        panic!("latest");
    };
    let Some(v1::interaction::Shape::Signal(signal)) = &mut interaction.shape else {
        panic!("a signal");
    };
    signal.payload.as_mut().expect("a payload").r#type = Some(reference);
    assert_eq!(
        refusal(&model),
        "`Sensors.latest` has the payload type `veh.other.Thing`, a struct of another package, which the codec module does not convert yet"
    );
}

/// An internal payload root has no `encode`/`decode`: `<base>.ts` does not
/// export its type. It stays in `PAYLOAD_TYPES`, which equals the wasm list.
#[test]
fn an_internal_payload_root_is_skipped() {
    let source = module(&common_model(), "veh.common");
    assert!(
        source.contains("  \"veh.common.RawWheelFrame\",\n"),
        "{source}"
    );
    for item in [
        "encodeRawWheelFrame",
        "decodeRawWheelFrame",
        "packRawWheelFrame",
        "codecRawWheelFrame",
    ] {
        assert!(!source.contains(item), "`{item}` in:\n{source}");
    }
}

/// An interaction whose payload type is internal is refused: its entry would
/// name a codec the module cannot write.
#[test]
fn an_internal_interaction_payload_is_refused() {
    let mut model = common_model();
    declaration(&mut model, "SensorReading").visibility = v1::Visibility::Internal as i32;
    assert_eq!(
        refusal(&model),
        "`Sensors.latest` has the payload type `veh.common.SensorReading`, which is internal; `<base>.ts` does not export it, so the codec module cannot name it"
    );
}

/// An interface named after an export of the module is refused, with both
/// names.
#[test]
fn an_interface_named_as_a_reserved_name_is_refused() {
    for reserved in ["RULES", "fb", "ridl_std_codec"] {
        let mut model = common_model();
        let interface = model
            .interfaces
            .iter_mut()
            .find(|interface| {
                matches!(&interface.identity, Some(v1::interface::Identity::Declared(name)) if name.declared == "Sensors")
            })
            .expect("Sensors");
        interface.identity = Some(v1::interface::Identity::Declared(v1::Spellings {
            declared: reserved.to_string(),
            ..Default::default()
        }));
        assert_eq!(
            refusal(&model),
            format!(
                "`{reserved}` in package `veh.common` collides with `{reserved}`, which the codec module also declares"
            )
        );
    }
}

/// Sets the payload of `Sensors.<member>`, a signal or an event, to a
/// foreign named scalar `<package>.<name>` with a finite bound.
fn set_foreign_scalar_payload(model: &mut v1::Model, member: &str, package: &str, name: &str) {
    let index = model.foreign.len() as u32;
    model.foreign.push(v1::ForeignDeclaration {
        package: package.to_string(),
        declaration: Some(v1::Declaration {
            name: Some(v1::Spellings {
                declared: name.to_string(),
                ..Default::default()
            }),
            visibility: v1::Visibility::Public as i32,
            kind: Some(v1::declaration::Kind::Scalar(v1::Scalar::default())),
            ..Default::default()
        }),
    });
    let reference = v1::TypeRef {
        reference: format!("{package}.{name}"),
        resolved: true,
        package: package.to_string(),
        foreign: true,
        index,
        kind: v1::DeclKind::Unspecified as i32,
    };
    let interface = model.interfaces.iter_mut().find(|interface| {
        matches!(&interface.identity, Some(v1::interface::Identity::Declared(name)) if name.declared == "Sensors")
    }).expect("Sensors");
    let slot = interface
        .slots
        .iter_mut()
        .find(|slot| {
            matches!(&slot.occupant, Some(v1::interaction_slot::Occupant::Interaction(interaction))
                if interaction.name.as_ref().is_some_and(|name| name.declared == member))
        })
        .expect("the member");
    let Some(v1::interaction_slot::Occupant::Interaction(interaction)) = &mut slot.occupant else {
        panic!("an interaction");
    };
    let payload = match &mut interaction.shape {
        Some(v1::interaction::Shape::Signal(signal)) => signal.payload.as_mut(),
        Some(v1::interaction::Shape::Event(event)) => event.payload.as_mut(),
        _ => panic!("a signal or an event"),
    }
    .expect("a payload");
    payload.r#type = Some(reference);
    payload.flatbuffers_max_size = Some(16);
}

/// Two foreign payload types whose `codec<Package><Name>` constants spell
/// the same are refused, with both names.
#[test]
fn two_foreign_payload_types_that_spell_one_constant_are_refused() {
    let mut model = common_model();
    set_foreign_scalar_payload(&mut model, "latest", "a.b", "C");
    set_foreign_scalar_payload(&mut model, "result", "a", "BC");
    assert_eq!(
        refusal(&model),
        "`a.BC` in package `veh.common` collides with `a.b.C`, which the codec module also declares"
    );
}

/// A local payload type whose `codec<Name>` constant spells a foreign one is
/// refused, with both names.
#[test]
fn a_local_payload_type_that_spells_a_foreign_constant_is_refused() {
    let mut model = common_model();
    // `Sensors.profile` names `ridl.std.Name`, whose constant is
    // `codecRidlStdName`.
    declaration(&mut model, "SensorReading")
        .name
        .as_mut()
        .expect("named")
        .declared = "RidlStdName".to_string();
    assert_eq!(
        refusal(&model),
        "`ridl.std.Name` in package `veh.common` collides with `RidlStdName`, which the codec module also declares"
    );
}

/// A package with no payload type gets no codec module: `ridl build` writes
/// no file for it.
#[test]
fn a_package_without_a_payload_type_has_no_codec_module() {
    let output = ridlc::compile(
        "only.ridl",
        "package only\n\n/// A limit.\nconst LIMIT : integer = 6\n",
    );
    assert!(
        output
            .diagnostics
            .iter()
            .all(|diagnostic| diagnostic.severity != ridl_core::diag::Severity::Error),
        "{:?}",
        output.diagnostics
    );
    let model = codegen::lower(&output.package, &[]);
    assert!(
        generate_codec(&model, "only").expect("generates").is_none(),
        "a package with no payload type has no codec module"
    );
}

/// The conversions the record's table states, over the fixture's `Extras`
/// and `Pick`: a 64-bit integer is a `bigint`, bytes are read back as a
/// `Uint8Array`, a boxed arm is
/// unboxed, an array of structs or enums is converted element by element,
/// an optional vector packs as `[]` when absent and reads as present, and a
/// field named after a TypeScript keyword is read through `flatc`'s `_`.
#[test]
fn the_extras_and_pick_conversions() {
    let source = module(&common_model(), "veh.common");
    for line in [
        "function packExtrasWide(value: { big: bigint; sparse: readonly t.Speed[] }, _at: string): fb.ExtrasWideT {",
        "  tuple.field2 = [...value.sparse];",
        "  object.blob = globalThis.Array.from(value.blob);",
        "    blob: globalThis.Uint8Array.from(object.blob) as globalThis.Uint8Array,",
        "  object.readings = value.readings.map((element) => packSensorReading(element));",
        "    readings: object.readings.map((element) => unpackSensorReading(element)),",
        "  object.gears = [...value.gears];",
        "    gears: object.gears.map((element) => unpackGearPosition(element)),",
        "  object.maybe = value.maybe === globalThis.undefined ? [] : [...value.maybe];",
        "    maybe: object.maybe.map((element) => t.makeSpeedUnchecked(element)),",
        "  object.tag = value.tag === globalThis.undefined ? [] : globalThis.Array.from(value.tag);",
        "    tag: globalThis.Uint8Array.from(object.tag) as globalThis.Uint8Array,",
        "  object.notes = value.notes === globalThis.undefined ? [] : value.notes.map(([key, value]) => { const entry = new fb.ExtrasNotesEntryT(); entry.key = $rt.checkWellFormed(key, \"veh.common.Extras.notes.key\"); entry.value = $rt.checkWellFormed(value, \"veh.common.Extras.notes.value\"); return entry; });",
        "    notes: object.notes.map((entry) => [ridl_std.makeLabelUnchecked(entry.key as string), ridl_std.makeNameUnchecked(entry.value as string)] as const),",
        "  object.pair = packPairsPair(value.pair, \"veh.common.Pairs.pair\");",
        "  object.list = value.list.map((element) => packPairsListElement(element, \"veh.common.Pairs.list[]\"));",
        "function packPairsPair(value: { text: string; count: t.Speed }, at: string): fb.PairsPairT {",
        "  tuple.field1 = $rt.checkWellFormed(value.text, at + \".text\");",
        "  tuple.field2 = packPairsListElementDeep(value.deep, at + \".deep\");",
        "  tuple.field1 = $rt.checkWellFormed(value.word, at + \".word\");",
        "  object.default_ = value.default;",
        "    new: t.makeCounterUnchecked(object.new_),",
        "  object.class_ = value.class;",
        "      return new fb.PickT(fb.PickUnion.speed, new fb.PickSpeedBoxT(value.value));",
        "      return { kind: \"speed\", value: t.makeSpeedUnchecked((object.value as fb.PickSpeedBoxT).value) };",
        "      return new fb.PickT(fb.PickUnion.gear, new fb.PickGearBoxT(value.value));",
        "      return { kind: \"gear\", value: unpackGearPosition((object.value as fb.PickGearBoxT).value) };",
    ] {
        assert!(source.contains(line), "no `{line}` in:\n{source}");
    }
    assert!(!source.contains("if (object.maybe !== null)"), "{source}");
}

/// A `codec<Name>` constant is declared only for a payload type an interface
/// entry names; a foreign one is always named by an entry.
#[test]
fn only_the_constants_an_entry_names_are_declared() {
    let source = module(&common_model(), "veh.common");
    for name in [
        "SpeedLimitPayload",
        "GearPosition",
        "WarningFlags",
        "SensorFault",
    ] {
        assert!(
            !source.contains(&format!("const codec{name}:")),
            "`codec{name}` in:\n{source}"
        );
        assert!(
            source.contains(&format!("export function encode{name}(")),
            "{source}"
        );
    }
    assert!(
        source.contains("const codecSetting: $rt.PayloadCodec<t.Setting>"),
        "{source}"
    );
}

/// An optional array element, map key or map value is refused, as the
/// generated Rust codec refuses it: FlatBuffers has no absent element.
#[test]
fn an_optional_element_key_or_value_is_refused() {
    let mut model = common_model();
    let Some(v1::r#type::Kind::Array(array)) = &mut field(&mut model, "SensorBounds", 1).kind
    else {
        panic!("`SensorBounds.readings` is an array");
    };
    array.element.as_mut().expect("an element").optional = true;
    assert_eq!(
        refusal(&model),
        "`veh.common.SensorBounds` reaches an array element that is optional, which FlatBuffers cannot represent: only a table field may be absent"
    );
    for (position, what) in [(0, "a map key"), (1, "a map value")] {
        let mut model = common_model();
        let Some(v1::r#type::Kind::Map(map)) = &mut field(&mut model, "SensorBounds", 3).kind
        else {
            panic!("`SensorBounds.meta` is a map");
        };
        let ty = if position == 0 {
            map.key.as_mut()
        } else {
            map.value.as_mut()
        };
        ty.expect("typed").optional = true;
        assert_eq!(
            refusal(&model),
            format!(
                "`veh.common.SensorBounds` reaches {what} that is optional, which FlatBuffers cannot represent: only a table field may be absent"
            )
        );
    }
}

/// The model of the fixture `tests/fixtures/codec-foreign-only`, package
/// `veh.names`, whose only payload root is `ridl.std.Name`.
fn names_model() -> v1::Model {
    let mut db = ridl_core::RidlDatabase::default();
    let entry = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/codec-foreign-only");
    let output = ridlc::compile_workspace(&mut db, &entry)
        .unwrap_or_else(|error| panic!("load {}: {error}", entry.display()));
    assert!(
        output
            .diagnostics
            .iter()
            .all(|diagnostic| diagnostic.severity != ridl_core::diag::Severity::Error),
        "the fixture must compile with no error, got: {:?}",
        output.diagnostics,
    );
    let package = output
        .checked
        .iter()
        .find(|checked| checked.ir.name == "veh.names")
        .expect("the fixture declares veh.names")
        .ir
        .clone();
    codegen::lower(&package, &[&output.std_ir])
}

/// With no payload type of its own the codec module does not import the barrel
/// of `flatc`, so the code of `flatc` for the tables of the package is not
/// part of its check. Each table here has no bound, and the one payload type is
/// of `ridl.std`.
#[test]
fn a_module_without_the_barrel_accepts_the_names_of_its_tables() {
    let copy = tempfile::tempdir().expect("a temp dir");
    let fixture = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/codec-foreign-only");
    std::fs::copy(fixture.join("ridl.toml"), copy.path().join("ridl.toml"))
        .expect("copy the manifest");
    std::fs::write(
        copy.path().join("names.ridl"),
        "package veh.names\n\
         struct X { a : [Name; 0..100000000] }\n\
         struct XT { a : [Name; 0..100000000] }\n\
         interface Names {\n  command rename(name: Name) @[..50ms]\n}\n",
    )
    .expect("write the source");
    let mut db = ridl_core::RidlDatabase::default();
    let output = ridlc::compile_workspace(&mut db, copy.path()).expect("load the package");
    let package = &output
        .checked
        .iter()
        .find(|checked| checked.ir.name == "veh.names")
        .expect("the source declares veh.names")
        .ir;
    let source = module(&codegen::lower(package, &[&output.std_ir]), "veh.names");
    assert!(!source.contains("import * as fb"), "{source}");
}

/// A package whose only payload root is a foreign scalar gets a module: its
/// interface table, over the foreign package's codec module, with no builder,
/// `<base>.ts` or barrel import, because the package has no table of its own.
/// `codec_imports` names the foreign package, under the same predicate.
#[test]
fn a_package_whose_only_payload_root_is_foreign_gets_a_module_without_a_barrel() {
    let model = names_model();
    let source = module(&model, "veh.names");
    for line in [
        "import * as $rt from \"@driftsys/ridl-runtime\";",
        "import type * as ridl_std from \"./ridl.std.js\";",
        "import * as ridl_std_codec from \"./ridl.std.codec.js\";",
        "export const PAYLOAD_TYPES = [\n] as const;",
        "const codecRidlStdName: $rt.PayloadCodec<ridl_std.Name> = { type: \"ridl.std.Name\", encode: ridl_std_codec.encodeName, decode: ridl_std_codec.decodeName };",
        "  rename: { iface: 1, ord: 1, kind: \"command\", request: codecRidlStdName },",
    ] {
        assert!(source.contains(line), "no `{line}` in:\n{source}");
    }
    for absent in [
        "flatbuffers",
        "import type * as t",
        "import * as fb",
        "./veh/names.js",
    ] {
        assert!(!source.contains(absent), "`{absent}` in:\n{source}");
    }
    assert_eq!(
        ridl_backend_ts::codec_imports(&model).expect("the module generates"),
        BTreeSet::from(["ridl.std".to_string()])
    );
    // A package with no payload root at all imports nothing.
    let output = ridlc::compile(
        "only.ridl",
        "package only\n\n/// A limit.\nconst LIMIT : integer = 6\n",
    );
    let model = codegen::lower(&output.package, &[]);
    assert!(
        ridl_backend_ts::codec_imports(&model)
            .expect("generates")
            .is_empty()
    );
}

/// The interface of `model` named `name`.
fn interface<'a>(model: &'a mut v1::Model, name: &str) -> &'a mut v1::Interface {
    model
        .interfaces
        .iter_mut()
        .find(|interface| {
            matches!(&interface.identity, Some(v1::interface::Identity::Declared(spelled)) if spelled.declared == name)
        })
        .unwrap_or_else(|| panic!("the model declares the interface `{name}`"))
}

/// Renames the interface `Sensors` of `model` to `name`.
fn rename_sensors(model: &mut v1::Model, name: &str) {
    interface(model, "Sensors").identity = Some(v1::interface::Identity::Declared(v1::Spellings {
        declared: name.to_string(),
        ..Default::default()
    }));
}

/// Every reserved name of the file, taken by an interface, is refused.
#[test]
fn every_reserved_name_is_refused() {
    for reserved in [
        "flatbuffers",
        "t",
        "fb",
        "CATALOG_NAME",
        "CATALOG_HASH",
        "PAYLOAD_TYPES",
        "RULES",
    ] {
        let mut model = common_model();
        rename_sensors(&mut model, reserved);
        assert_eq!(
            refusal(&model),
            format!(
                "`{reserved}` in package `veh.common` collides with `{reserved}`, which the codec module also declares"
            )
        );
    }
}

/// Both functions that the module writes for `signalChecks`, taken by an
/// interface of a package with a signal, are refused.
#[test]
fn every_signal_helper_name_is_refused() {
    for reserved in ["signalChecks", "signalCheck"] {
        let mut model = common_model();
        rename_sensors(&mut model, reserved);
        assert_eq!(
            refusal(&model),
            format!(
                "`{reserved}` in package `veh.common` collides with `runtime signal helper {reserved}`, which the codec module also declares"
            )
        );
    }
}

/// An interface that takes the name of the client class of another interface
/// is refused, with an error that names both.
///
/// Mutation: skip the registration of the client class name.
#[test]
fn an_interface_named_as_a_client_class_is_refused() {
    let mut model = cabin_model();
    interface(&mut model, "Horn").identity =
        Some(v1::interface::Identity::Declared(v1::Spellings {
            declared: "CabinClient".to_string(),
            ..Default::default()
        }));
    assert_eq!(
        refusal(&model),
        "`CabinClient` in package `veh.cabin` collides with `Cabin client class`, which the \
         codec module also declares"
    );
}

/// An interface with no member that the client class carries has no client
/// class, so its name leaves `<Name>Client` free.
///
/// Mutation: register the client class name of every interface.
#[test]
fn an_interface_without_a_carried_member_reserves_no_client_class_name() {
    let mut model = cabin_model();
    // A signal with an init override has no method, so `Horn` has no member
    // for the class to carry.
    let horn = interface(&mut model, "Horn");
    for slot in &mut horn.slots {
        if let Some(v1::interaction_slot::Occupant::Interaction(interaction)) = &mut slot.occupant
            && let Some(v1::interaction::Shape::Signal(signal)) = &mut interaction.shape
        {
            signal.declared_init = Some("1".to_string());
        }
    }
    interface(&mut model, "Cabin").identity =
        Some(v1::interface::Identity::Declared(v1::Spellings {
            declared: "HornClient".to_string(),
            ..Default::default()
        }));
    let source = module(&model, "veh.cabin");
    assert!(
        source.contains("export class HornClientClient {"),
        "{source}"
    );
    assert!(!source.contains("export class HornClient {"), "{source}");
}

/// A member whose name is a method of the client class that the module writes
/// for another purpose is refused.
///
/// Mutation: drop one name from the list of the taken method names.
#[test]
fn a_member_named_as_a_method_of_the_client_class_is_refused() {
    for (member, taken) in [
        ("bind", "the static method `bind`"),
        ("constructor", "the constructor"),
        ("onEvent", "the method `onEvent`"),
    ] {
        let mut model = common_model();
        let sensors = interface(&mut model, "Sensors");
        let slot = sensors
            .slots
            .iter_mut()
            .find_map(|slot| match slot.occupant.as_mut() {
                Some(v1::interaction_slot::Occupant::Interaction(interaction))
                    if interaction.name.as_ref().map(|n| n.declared.as_str())
                        == Some("setLimit") =>
                {
                    Some(interaction)
                }
                _ => None,
            })
            .expect("Sensors declares setLimit");
        slot.name = Some(v1::Spellings {
            declared: member.to_string(),
            ..Default::default()
        });
        assert_eq!(
            refusal(&model),
            format!(
                "`Sensors.{member}` in package `veh.common` collides with {taken} of the client \
                 class `SensorsClient`, which the codec module also declares"
            )
        );
    }
}

/// Renames the member `from` of the interface `Sensors` to `to`.
fn rename_sensors_member(model: &mut v1::Model, from: &str, to: &str) {
    rename_member(model, "Sensors", from, to);
}

/// Renames the member `from` of the interface `name` to `to`.
fn rename_member(model: &mut v1::Model, name: &str, from: &str, to: &str) {
    let sensors = interface(model, name);
    let interaction = sensors
        .slots
        .iter_mut()
        .find_map(|slot| match slot.occupant.as_mut() {
            Some(v1::interaction_slot::Occupant::Interaction(interaction))
                if interaction.name.as_ref().map(|n| n.declared.as_str()) == Some(from) =>
            {
                Some(interaction)
            }
            _ => None,
        })
        .unwrap_or_else(|| panic!("{name} declares {from}"));
    interaction.name = Some(v1::Spellings {
        declared: to.to_string(),
        ..Default::default()
    });
}

/// A member whose name equals a method that another member generates is
/// refused, with an error that names both members. A signal generates
/// `subscribeX`, `x`, `readX` and `watchX`, and an event `subscribeX`.
///
/// Mutation: leave one of the four signal method names out of the list that
/// `check_names` registers, or leave the event's `subscribe` name out.
#[test]
fn a_member_named_as_a_generated_method_is_refused() {
    for (from, to, other) in [
        ("setLimit", "subscribeLatest", "latest"),
        ("setLimit", "readLatest", "latest"),
        ("setLimit", "watchLatest", "latest"),
        ("setLimit", "subscribeResult", "result"),
        ("result", "latest", "latest"),
    ] {
        let mut model = common_model();
        rename_sensors_member(&mut model, from, to);
        let method = if to == "latest" {
            "subscribeLatest"
        } else {
            to
        };
        assert_eq!(
            refusal(&model),
            format!(
                "`Sensors.{to}` in package `veh.common` generates the method `{method}`, which \
                 collides with the method `{method}` that `Sensors.{other}` generates in the \
                 client class `SensorsClient`"
            ),
            "{from} renamed {to}"
        );
    }
}

/// A signal named after a method of the class that the module writes for
/// another purpose is refused, as a command or a query is.
///
/// Mutation: register the reserved method names only for commands and queries.
#[test]
fn a_signal_named_as_a_reserved_method_is_refused() {
    for (member, taken) in [
        ("bind", "the static method `bind`"),
        ("onEvent", "the method `onEvent`"),
    ] {
        let mut model = common_model();
        rename_sensors_member(&mut model, "latest", member);
        assert_eq!(
            refusal(&model),
            format!(
                "`Sensors.{member}` in package `veh.common` collides with {taken} of the client \
                 class `SensorsClient`, which the codec module also declares"
            )
        );
    }
}

/// A declaration named as the event union of an interface is refused, with an
/// error that names both; an interface with no event reserves no such name.
///
/// Mutation: skip the registration of the event union name, or register it
/// for an interface with no event.
#[test]
fn an_interface_named_as_an_event_union_is_refused() {
    let mut model = cabin_model();
    interface(&mut model, "Horn").identity =
        Some(v1::interface::Identity::Declared(v1::Spellings {
            declared: "CabinEvent".to_string(),
            ..Default::default()
        }));
    assert_eq!(
        refusal(&model),
        "`CabinEvent` in package `veh.cabin` collides with `Cabin event union`, which the \
         codec module also declares"
    );
    // `Horn` has a signal and no event, so `HornEvent` stays free.
    let mut model = cabin_model();
    interface(&mut model, "Cabin").identity =
        Some(v1::interface::Identity::Declared(v1::Spellings {
            declared: "HornEvent".to_string(),
            ..Default::default()
        }));
    let source = module(&model, "veh.cabin");
    assert!(source.contains("export type HornEventEvent ="), "{source}");
    assert!(!source.contains("export type HornEvent ="), "{source}");
}

/// A signal and an event become methods only when the client class can say
/// what the channel holds before its first value and what type it decodes to:
/// a signal with an init override, or whose payload type has no init function,
/// gets no method, and the class says why.
///
/// Mutation: drop the init test of `discover_feed`.
#[test]
fn a_signal_without_a_usable_init_has_no_method() {
    let source = module(&common_model(), "veh.common");
    assert!(
        source.contains("// extras has no method: its payload type has no init function"),
        "{source}"
    );
    assert!(!source.contains("  extras(): "), "{source}");
    let mut model = common_model();
    let sensors = interface(&mut model, "Sensors");
    for slot in &mut sensors.slots {
        if let Some(v1::interaction_slot::Occupant::Interaction(interaction)) = &mut slot.occupant
            && let Some(v1::interaction::Shape::Signal(signal)) = &mut interaction.shape
            && interaction.name.as_ref().map(|n| n.declared.as_str()) == Some("note")
        {
            signal.declared_init = Some("x".to_string());
        }
    }
    let source = module(&model, "veh.common");
    assert!(
        source.contains("// note has no method: its `= value` init override"),
        "{source}"
    );
    assert!(!source.contains("  note(): "), "{source}");
}

/// A signal whose payload type has no `init<Name>` function in the types
/// module gets no method, although the model calls the type derivable: the
/// codec module must never reference a function the types module lacks.
///
/// Mutation: decide from `Declaration.init.derivable` alone (call
/// `generate_codec`), or skip the init-function test of `discover_feed`.
#[test]
fn a_signal_payload_without_an_emitted_init_has_no_method() {
    let (model, package) = fixture_parts("codec-no-init", "probe.gauge");
    let domain = ridl_backend_ts::generate(&package).unwrap().source;
    assert!(!domain.contains("function initHolder("), "{domain}");
    let codec = generate_codec_with(&model, &package, &[], "probe.gauge")
        .expect("the codec generates")
        .expect("the package has a payload type")
        .source;
    assert!(
        codec.contains("// level has no method: its payload type has no init function"),
        "{codec}"
    );
    assert!(!codec.contains("initHolder"), "{codec}");
    assert!(codec.contains("  async set("), "{codec}");
    assert_inits_exist(&domain, &codec);
}

/// A signal that gets a method has its init function in the types module,
/// in every fixture that has one.
///
/// Mutation: write `t.init<Name>` for a different name than the function.
#[test]
fn every_init_function_the_codec_names_is_exported() {
    for (fixture, package) in [
        ("codec", "veh.common"),
        ("codec-bare-signal", "bare.gauge"),
        ("codec-names", "names"),
    ] {
        let (model, parts) = fixture_parts(fixture, package);
        let domain = ridl_backend_ts::generate(&parts).unwrap().source;
        let codec = generate_codec_with(&model, &parts, &[], package)
            .expect("the codec generates")
            .expect("the package has a payload type")
            .source;
        assert!(codec.contains("t.init"), "{fixture} uses no init function");
        assert_inits_exist(&domain, &codec);
    }
}

/// A module whose signal payload needs no constructor helper still imports
/// the types module as a value, because the client calls `t.init<Name>`.
///
/// Mutation: drop `needs_domain_values = true` from `discover_feed`.
#[test]
fn a_signal_client_imports_the_types_module_as_a_value() {
    let text = "package flag.demo\n\n/// A flag.\nstruct Flag {\n  /// On.\n  on: boolean\n}\n\n/// A beacon.\ninterface Beacon {\n  /// The state.\n  signal on : Flag @1s\n}\n";
    let output = ridlc::compile("flag.ridl", text);
    assert!(
        output
            .diagnostics
            .iter()
            .all(|d| d.severity != ridl_core::diag::Severity::Error),
        "{:?}",
        output.diagnostics
    );
    let model = codegen::lower(&output.package, &[]);
    let source = generate_codec_with(&model, &output.package, &[], "flag.demo")
        .expect("the codec generates")
        .expect("the package has a payload type")
        .source;
    assert!(source.contains("t.initFlag"), "{source}");
    assert!(source.contains("import * as t from"), "{source}");
    assert!(!source.contains("import type * as t from"), "{source}");
}

/// The source of the codec module of an interface set whose names are also
/// names of parameters and locals of the generated client code.
fn shadowing_module() -> String {
    let mut text = String::from(
        "package shadow.demo\n\n/// A flag.\nstruct Flag {\n  /// On.\n  on: boolean\n}\n",
    );
    for name in [
        "port", "codec", "args", "raw", "opts", "listener", "client", "entry",
    ] {
        text.push_str(&format!(
            "\n/// An interface named `{name}`.\ninterface {name} {{\n  /// The state.\n  signal level : Flag @1s\n  /// A change.\n  event changed : Flag @[100ms..1s]\n  /// Sets the flag.\n  command set(flag: Flag) @[..50ms]\n  /// Reads the flag.\n  query get(): Flag @[..50ms]\n}}\n"
        ));
    }
    let output = ridlc::compile("shadow.ridl", &text);
    assert!(
        output
            .diagnostics
            .iter()
            .all(|d| d.severity != ridl_core::diag::Severity::Error),
        "{:?}",
        output.diagnostics
    );
    let model = codegen::lower(&output.package, &[]);
    generate_codec_with(&model, &output.package, &[], "shadow.demo")
        .expect("the codec generates")
        .expect("the package has a payload type")
        .source
}

/// A table read inside a function or a method body goes through the
/// `$table_<Name>` capture, because a parameter or a local of that body can
/// take the interface's own name, and no RIDL identifier starts with `$`.
///
/// Mutation: emit `{name}.{member}` instead of `$table_{name}.{member}` in a
/// call method, a feed method, `onEvent`, the constructor or `signalChecks`.
#[test]
fn a_table_is_read_through_its_capture_in_every_function() {
    let source = shadowing_module();
    let names = [
        "port", "codec", "args", "raw", "opts", "listener", "client", "entry",
    ];
    let members = ["level", "changed", "report", "read", "iface"];
    for name in names {
        // Each capture appears once.
        assert_eq!(
            source
                .matches(&format!("const $table_{name} = {name};"))
                .count(),
            1,
            "{name}: {source}"
        );
    }
    // A line that starts with a space is inside a function or a method body.
    // The filter also keeps table object rows, JSDoc lines and class fields,
    // which hold no bare table read. In such a line, a bare read is an
    // interface name followed by `.` and a table member name, with no name
    // character or `.` before it. The scan lists these and the test requires
    // none. Its member list is fixed, so the Deno fixture `codec-shadow` is
    // the check over every member name.
    // The shared helper `signalCheck` has a parameter named `entry`, which is
    // not a table read, so the scan leaves its body out.
    let helper = source.find("function signalCheck(").expect("the helper");
    let helper_end = helper + source[helper..].find("\n}\n").expect("its end");
    let scanned = format!("{}{}", &source[..helper], &source[helper_end..]);
    // The scan is not empty: every shadowing interface is read through its
    // capture inside a body.
    for name in names {
        let read = format!("$table_{name}.");
        assert!(
            scanned
                .lines()
                .any(|line| line.starts_with(' ') && line.contains(&read)),
            "{name}: no capture read in a body: {source}"
        );
    }
    let mut bare = Vec::new();
    for line in scanned.lines().filter(|line| line.starts_with(' ')) {
        for name in names {
            let needle = format!("{name}.");
            for (at, _) in line.match_indices(&needle) {
                let before = line[..at].chars().next_back();
                let after = &line[at + needle.len()..];
                let table_member = members.iter().any(|member| after.starts_with(member));
                let own = before.is_some_and(|c| {
                    c.is_ascii_alphanumeric() || matches!(c, '_' | '$' | '#' | '.')
                });
                if table_member && !own {
                    bare.push(line.trim().to_string());
                }
            }
        }
    }
    assert!(bare.is_empty(), "bare table reads: {bare:#?}\n{source}");
}

/// `signalChecks` reads the table of an interface that has a signal and no
/// client class through a capture that it declares itself.
///
/// Mutation: leave the capture of an interface with no class out of
/// `emit_signal_checks`.
#[test]
fn signal_checks_capture_the_table_of_an_interface_with_no_class() {
    let text = "package only\n\n/// A level.\ntype Level : integer [0..9]\n\n/// A widget.\ninternal interface Widget {\n  /// The level.\n  signal level : Level = 1 @10ms\n}\n";
    let source = module(&text_model(text), "only");
    assert!(source.contains("$table_Widget.level"), "{source}");
    assert!(!source.contains("class WidgetClient"), "{source}");
    assert_eq!(
        source.matches("const $table_Widget = Widget;").count(),
        1,
        "{source}"
    );
}

/// An interface with no signal and no client class has no capture.
///
/// Mutation: treat every interface as having signals in `emit_signal_checks`.
#[test]
fn an_interface_with_no_signal_and_no_class_has_no_capture() {
    let text = "package only\n\n/// A level.\ntype Level : integer [0..9]\n\n/// A widget.\ninternal interface Widget {\n  /// The level.\n  signal level : Level = 1 @10ms\n}\n\n/// A gadget.\ninternal interface Gadget {\n  /// A change.\n  event changed : Level @[10ms..1s]\n}\n";
    let source = module(&text_model(text), "only");
    assert!(!source.contains("$table_Gadget"), "{source}");
}

/// The collision checks cover an interface that has only a signal.
///
/// Mutation: make `has_client` look at call members only.
#[test]
fn a_signal_only_interface_refuses_a_reserved_member_name() {
    let mut model = fixture_model("codec-bare-signal", "bare.gauge");
    rename_member(&mut model, "Gauge", "level", "bind");
    assert_eq!(
        refusal(&model),
        "`Gauge.bind` in package `bare.gauge` collides with the static method `bind` of the \
         client class `GaugeClient`, which the codec module also declares"
    );
}

/// A command takes its bound from the member's recorded maximum, in
/// milliseconds with a fraction when the maximum is not a whole number of
/// them, and a member with no recorded maximum requires `opts.bound`.
///
/// Mutation: write `opts?` for a member with no maximum, or the maximum
/// without the division by 1000.
#[test]
fn a_call_bound_comes_from_the_recorded_maximum() {
    for (max_us, bound) in [
        ("50000", Some("50")),
        ("1500", Some("1.5")),
        ("2500", Some("2.5")),
        ("999", Some("0.999")),
        ("1005", Some("1.005")),
        ("2147483647000", Some("2147483647")),
        ("0", None),
        ("2147483647001", None),
        ("2147483648000", None),
        ("not a number", None),
    ] {
        let mut model = common_model();
        let sensors = interface(&mut model, "Sensors");
        for slot in &mut sensors.slots {
            if let Some(v1::interaction_slot::Occupant::Interaction(interaction)) =
                &mut slot.occupant
                && interaction.name.as_ref().map(|n| n.declared.as_str()) == Some("setLimit")
            {
                interaction.timing = Some(v1::Timing {
                    max_us: Some(max_us.to_string()),
                    ..Default::default()
                });
            }
        }
        let source = module(&model, "veh.common");
        let method = source
            .lines()
            .find(|line| line.starts_with("  async setLimit("))
            .unwrap_or_else(|| panic!("no setLimit method in:\n{source}"));
        match bound {
            Some(ms) => {
                assert!(
                    method.contains("opts?: globalThis.Partial<$rt.CallOptions>"),
                    "{method}"
                );
                let call = format!("{{ ...opts, bound: opts?.bound ?? {ms} }});");
                assert!(source.contains(&call), "no `{call}` in:\n{source}");
            }
            None => {
                assert!(method.contains(", opts: $rt.CallOptions)"), "{method}");
                assert!(!method.contains("opts?"), "{method}");
            }
        }
    }
}

/// A member of an internal interface has no method, so the interface has no
/// client class.
///
/// Mutation: drop the internal-interface test of `discover_call`.
#[test]
fn an_internal_interface_gets_no_client_class() {
    let mut model = common_model();
    interface(&mut model, "Sensors").visibility = v1::Visibility::Internal as i32;
    let source = module(&model, "veh.common");
    assert!(!source.contains("class SensorsClient"), "{source}");
}

/// A parameter with both a doc and rules gets its doc, a line break, then its
/// rules, in one `@param` tag.
///
/// Mutation: drop the line break between the doc and `Rules:` in `call_docs`,
/// or clear the doc there.
#[test]
fn a_param_with_a_doc_and_rules_lists_both() {
    let mut model = cabin_model();
    let level = interface(&mut model, "Cabin")
        .slots
        .iter_mut()
        .filter_map(|slot| match &mut slot.occupant {
            Some(v1::interaction_slot::Occupant::Interaction(i)) => Some(i),
            _ => None,
        })
        .find(|i| i.name.as_ref().is_some_and(|n| n.declared == "setLevel"))
        .and_then(|i| match &mut i.shape {
            Some(v1::interaction::Shape::Command(c)) => c.params.first_mut(),
            _ => None,
        })
        .expect("setLevel has a parameter");
    assert!(!level.rules.is_empty());
    level.doc = "The level.".to_string();
    let source = module(&model, "veh.cabin");
    assert!(
        source.contains("   * @param level - The level.\n   * Rules:\n   * - range 0 ..= 100\n"),
        "{source}"
    );
}

/// An interface with only events binds over `EventSource` alone.
///
/// Mutation: add `SignalReader` to the port list of an event-only interface in
/// `emit_client`.
#[test]
fn an_event_only_interface_binds_over_an_event_source() {
    let mut model = common_model();
    interface(&mut model, "Sensors").slots.retain(|slot| {
        matches!(
            &slot.occupant,
            Some(v1::interaction_slot::Occupant::Interaction(i)) if i.kind() == v1::Kind::Event
        )
    });
    let source = module(&model, "veh.common");
    assert!(
        source.contains(
            "static bind<P extends $rt.EventSource>(port: P, codec: $rt.Codec): SensorsClient"
        ),
        "{source}"
    );
}

/// An internal interface with a stream member gets no client class and no
/// table entry for the stream, as one with a command does.
///
/// Mutation: drop the internal-interface test of `discover_stream`.
#[test]
fn an_internal_interface_with_a_stream_gets_no_client_class() {
    let mut model = streams_model();
    let visible = module(&model, "streams.demo");
    assert!(visible.contains("class FeedClient"), "{visible}");
    interface(&mut model, "Feed").visibility = v1::Visibility::Internal as i32;
    let source = module(&model, "streams.demo");
    assert!(!source.contains("class FeedClient"), "{source}");
    assert!(!source.contains("  scalars:"), "{source}");
}

/// A call whose payload has no finite bound has no table entry and no method,
/// and the class says why.
///
/// Mutation: drop the unbounded-payload branch of `discover_call`.
#[test]
fn a_call_with_an_unbounded_payload_has_no_method() {
    let mut model = common_model();
    let root = model
        .declarations
        .iter()
        .position(|d| d.name.as_ref().unwrap().declared == "DriverProfile")
        .unwrap();
    model
        .flatbuffers
        .as_mut()
        .unwrap()
        .roots
        .iter_mut()
        .filter(|r| r.tuple.is_none() && r.declaration as usize == root)
        .for_each(|r| r.bound = None);
    let source = module(&model, "veh.common");
    assert!(
        source.contains(
            "// profile has no method: veh.common.DriverProfile has no finite FlatBuffers bound"
        ),
        "{source}"
    );
    assert!(!source.contains("async profile("), "{source}");
    assert!(source.contains("async setLimit("), "{source}");
}

/// An optional parameter is typed `T | undefined` in the method signature.
///
/// Mutation: drop the `| undefined` suffix in `discover_call`.
#[test]
fn an_optional_parameter_is_typed_with_undefined() {
    let mut model = common_model();
    let sensors = interface(&mut model, "Sensors");
    for slot in &mut sensors.slots {
        if let Some(v1::interaction_slot::Occupant::Interaction(interaction)) = &mut slot.occupant
            && interaction.name.as_ref().map(|n| n.declared.as_str()) == Some("setLimit")
            && let Some(v1::interaction::Shape::Command(command)) = &mut interaction.shape
        {
            command.params[0].r#type.as_mut().unwrap().optional = true;
        }
    }
    let source = module(&model, "veh.common");
    assert!(
        source.contains("async setLimit(limit: t.Speed | undefined, actual: t.Speed,"),
        "{source}"
    );
}

/// A name that the runtime package exports is free for an interface: the
/// module reaches the runtime only through the `$rt` namespace import, and `$`
/// cannot occur in a RIDL name.
#[test]
fn an_interface_may_take_a_runtime_name() {
    for name in [
        "Codec",
        "SignalCheckEntry",
        "CodecError",
        "PayloadCodec",
        "checkWellFormed",
    ] {
        let mut model = common_model();
        rename_sensors(&mut model, name);
        let source = module(&model, "veh.common");
        assert!(
            source.contains("import * as $rt from \"@driftsys/ridl-runtime\";"),
            "{source}"
        );
        assert!(
            source.contains(&format!("export const {name} = {{")),
            "{source}"
        );
        assert!(source.contains("$rt.Codec"), "{source}");
        assert!(source.contains("$rt.CodecError"), "{source}");
        assert!(source.contains("$rt.PayloadCodec<"), "{source}");
        assert!(source.contains("$rt.checkWellFormed("), "{source}");
        // The client class takes the name with a suffix, so a bare name is one
        // that no identifier character follows.
        let bare_use = |bare: &str| {
            source.match_indices(bare).any(|(at, _)| {
                !source[at + bare.len()..]
                    .starts_with(|c: char| c.is_ascii_alphanumeric() || c == '_')
            })
        };
        for bare in [
            ": Codec",
            concat!(": Payload", "Codec<"),
            "new CodecError",
            ": SignalCheckEntry",
            concat!(" = check", "WellFormed("),
        ] {
            assert!(!bare_use(bare), "{bare}: {source}");
        }
    }
}

/// Text that a codec has verified is well-formed UTF-8, so the check that
/// throws `ConstraintError` belongs on the encode path only. A call on the
/// decode path would cost time on every read and could never fail.
///
/// Mutation: emit `$rt.checkWellFormed(` in an `unpack` function or in a
/// `decode` function.
#[test]
fn well_formed_text_is_checked_on_the_encode_path_only() {
    let source = module(&common_model(), "veh.common");
    // Split the module into its top-level functions: a block runs from its
    // `function` line to the next one.
    let mut blocks: Vec<(String, String)> = Vec::new();
    for line in source.lines() {
        let declaration = line.strip_prefix("export ").unwrap_or(line);
        if let Some(rest) = declaration.strip_prefix("function ") {
            let name: String = rest
                .chars()
                .take_while(|c| c.is_alphanumeric() || *c == '_')
                .collect();
            blocks.push((name, String::new()));
        }
        if let Some((_, body)) = blocks.last_mut() {
            body.push_str(line);
            body.push('\n');
        }
    }
    let on_decode_path = |name: &str| name.starts_with("decode") || name.starts_with("unpack");
    let on_encode_path = |name: &str| name.starts_with("encode") || name.starts_with("pack");
    let decode: Vec<_> = blocks.iter().filter(|(n, _)| on_decode_path(n)).collect();
    let encode: Vec<_> = blocks.iter().filter(|(n, _)| on_encode_path(n)).collect();
    // The fixture has strings, so the test is not vacuous.
    assert!(decode.len() > 10, "{source}");
    assert!(
        encode
            .iter()
            .any(|(n, b)| n == "packDriverProfile" && b.contains("$rt.checkWellFormed(")),
        "{source}"
    );
    assert!(
        encode
            .iter()
            .any(|(n, b)| n == "packSensorBounds" && b.contains("$rt.checkWellFormed(")),
        "{source}"
    );
    for (name, body) in decode {
        assert!(!body.contains("checkWellFormed"), "{name}: {body}");
    }
}

/// The alias of a foreign package reached through a field only (`ridl_std`
/// for `DriverProfile.name`) is a name of the file, so an interface of that
/// name is refused.
#[test]
fn an_interface_named_as_a_foreign_type_alias_is_refused() {
    let mut model = common_model();
    // Without `profile`, no payload type is foreign: `ridl.std` is reached
    // through fields alone.
    interface(&mut model, "Sensors").slots.retain(|slot| {
        !matches!(&slot.occupant, Some(v1::interaction_slot::Occupant::Interaction(interaction))
            if interaction.name.as_ref().is_some_and(|name| name.declared == "profile"))
    });
    let source = module(&model, "veh.common");
    assert!(!source.contains("ridl_std_codec"), "{source}");
    assert!(source.contains("import * as ridl_std from"), "{source}");
    rename_sensors(&mut model, "ridl_std");
    assert_eq!(
        refusal(&model),
        "`ridl_std` in package `veh.common` collides with `ridl_std`, which the codec module also declares"
    );
}

/// A struct named after an induced tuple of a field (`ExtrasWide`, the
/// tuple of `Extras.wide`) would give two `pack<Name>` converters, and is
/// refused.
#[test]
fn a_struct_named_as_a_reached_tuple_is_refused() {
    let mut model = common_model();
    declaration(&mut model, "SensorFault")
        .name
        .as_mut()
        .expect("named")
        .declared = "ExtrasWide".to_string();
    assert_eq!(
        refusal(&model),
        "`ExtrasWide` in package `veh.common` collides with `ExtrasWide`, which the codec module also declares"
    );
}

/// A `codec<Name>` constant no entry names is not declared, so it is not
/// registered: a local payload type `RidlStdName` that no entry names
/// generates beside the foreign `codecRidlStdName`.
#[test]
fn an_unused_constant_does_not_collide() {
    let mut model = common_model();
    declaration(&mut model, "SpeedLimitPayload")
        .name
        .as_mut()
        .expect("named")
        .declared = "RidlStdName".to_string();
    let source = module(&model, "veh.common");
    assert!(
        source.contains("export function encodeRidlStdName("),
        "{source}"
    );
    assert!(
        source.contains("const codecRidlStdName: $rt.PayloadCodec<ridl_std.Name>"),
        "{source}"
    );
    assert_eq!(source.matches("const codecRidlStdName").count(), 1);
}

/// The mutable live interaction of `model.interfaces[0]` at `slot`.
fn interaction_at(model: &mut v1::Model, slot: usize) -> &mut v1::Interaction {
    match model.interfaces[0].slots[slot].occupant.as_mut() {
        Some(v1::interaction_slot::Occupant::Interaction(interaction)) => interaction,
        _ => panic!("slot {slot} of the first interface holds a live interaction"),
    }
}

/// A member entry carries `limit` when the model records a limit for the
/// member, and no `limit` otherwise: the consumer reads each member's limit
/// from the table, so a limit the catalog records must reach it.
#[test]
fn a_member_entry_carries_the_recorded_limit() {
    let mut model = cabin_model();
    interaction_at(&mut model, 0).limit = Some(64);
    let source = module(&model, "veh.cabin");
    assert!(
        source.contains(
            "  temperature: { iface: 1, ord: 1, kind: \"signal\", payload: codecTemperature, limit: 64 },\n"
        ),
        "the entry of `temperature` carries `limit: 64`:\n{source}"
    );
    assert!(
        source
            .contains("  warning: { iface: 1, ord: 2, kind: \"event\", payload: codecWarning },\n"),
        "the entry of `warning`, which has no limit, carries none:\n{source}"
    );
}

/// The package `veh.hvac` of the Rust backend's `streams.ridl` fixture, without
/// its three members that reply with a stream: every stream it holds is a
/// parameter.
const STREAM_PARAMETERS: &str = "\
package veh.hvac

/// A temperature, in degrees Celsius.
type Temperature : integer [-40..85]

/// A fan level.
type FanLevel : integer [0..10]

/// A filter state.
struct FilterState {
  level: FanLevel
}

/// A climate report.
struct ClimateReport {
  temperature: Temperature
}

/// The cabin climate.
interface Cabin {
  /// The cabin temperature.
  signal cabinTemp : Temperature @1s

  /// A stream parameter and no other.
  command replayTrace(samples: <FilterState>) @[..50ms]

  /// A stream of bytes beside a named parameter.
  command putBlob(level: FanLevel, data: <bytes>) @[..50ms]

  /// A stream parameter and a named reply.
  query lookup(samples: <FilterState>): ClimateReport @[..50ms]
}
";

/// Every parameter-stream member gets a table entry and a method of the client.
/// A member of the same interface without a stream keeps its ordinary entry.
#[test]
fn parameter_stream_members_have_entries_in_the_interface_table() {
    let output = ridlc::compile("stream-parameters.ridl", STREAM_PARAMETERS);
    assert!(
        output
            .diagnostics
            .iter()
            .all(|diagnostic| diagnostic.severity != ridl_core::diag::Severity::Error),
        "the package must compile with no error, got: {:?}",
        output.diagnostics,
    );
    let model = codegen::lower(&output.package, &[]);
    let source = module(&model, "veh.hvac");
    assert!(
        source.contains("  cabinTemp: { iface: "),
        "`cabinTemp` has no entry in:\n{source}"
    );
    for member in ["replayTrace", "putBlob", "lookup"] {
        assert!(
            source.contains(&format!("  {member}: {{")),
            "`{member}` has no upload entry in:\n{source}"
        );
        assert!(
            source.contains(&format!("\n  {member}(")),
            "missing upload method {member}"
        );
    }
}

/// A package with reply streams and parameter streams is accepted: reply-only
/// queries and uploads get methods of the client.
#[test]
fn a_package_with_stream_replies_is_accepted() {
    let model = codegen::lower(&rust_fixture("streams.ridl"), &[]);
    match generate_codec(&model, "veh.hvac") {
        Ok(Some(_)) => {}
        Ok(None) => panic!("streams.ridl must have a codec module, got no file"),
        Err(GenerateError::Unrepresentable(message)) => {
            panic!("streams.ridl must be accepted, got: {message}")
        }
    }
}

/// The model of the fixture `tests/fixtures/codec-open`, package `open.demo`.
fn open_model() -> v1::Model {
    let mut db = ridl_core::RidlDatabase::default();
    let entry = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/codec-open");
    let output = ridlc::compile_workspace(&mut db, &entry)
        .unwrap_or_else(|error| panic!("load {}: {error}", entry.display()));
    // TYPL-406 (`missing-docs`) and TYPL-413 (an open enum with no value) are
    // the diagnostics the fixture draws.
    assert!(
        output
            .diagnostics
            .iter()
            .all(|diagnostic| matches!(diagnostic.code.as_str(), "TYPL-406" | "TYPL-413")),
        "the fixture must compile with no error, got: {:?}",
        output.diagnostics,
    );
    let package = output
        .checked
        .iter()
        .find(|checked| checked.ir.name == "open.demo")
        .expect("the fixture declares open.demo")
        .ir
        .clone();
    codegen::lower(&package, &[&output.std_ir])
}

#[test]
fn the_open_codec_module() {
    let source = module(&open_model(), "open.demo");
    // An open enum is converted by a pair of functions that keep every value
    // and refuse a value outside int32.
    assert!(
        source.contains("function unpackDtcStatus(raw: number | null): t.DtcStatusValue {"),
        "an open enum must unpack to its value type, got:\n{source}"
    );
    assert!(
        source.contains("function packDtcStatus(value: t.DtcStatusValue): number {"),
        "an open enum must pack from its value type, got:\n{source}"
    );
    assert!(
        source.contains("status: unpackDtcStatus(object.field1)")
            || source.contains("status: unpackDtcStatus(object.status)"),
        "a field of an open enum must use the unpack function, got:\n{source}"
    );
    // A required field of an open enum with no zero member is never absent.
    assert!(
        !source.contains("absent(\"open.demo.Report\", \"mode\")"),
        "an open enum field must not throw when absent, got:\n{source}"
    );
    // A required open enum with no zero member in the position of an induced
    // tuple is never absent either: the tuple converter unpacks it as a field.
    assert!(
        source.contains("mode: unpackMode(object.field2)"),
        "a tuple position of an open enum must use the unpack function, got:\n{source}"
    );
    assert!(
        !source.contains("absent(\"open.demo.ControlSelectParams\""),
        "an open enum tuple position must not throw when absent, got:\n{source}"
    );
    insta::assert_snapshot!("open", source);
}

/// A field of an open enum set of another package is checked against the
/// width of the set on encode, as a field of a local open set is; a strict
/// foreign set converts by assertion.
#[test]
fn a_foreign_open_enum_set_is_checked_against_its_width() {
    for (open, checked) in [(true, true), (false, false)] {
        let mut model = open_model();
        let reference = foreign_thing(
            &mut model,
            v1::declaration::Kind::EnumSet(v1::EnumSet {
                open,
                width: v1::IntWidth::U8 as i32,
                ..Default::default()
            }),
        );
        field(&mut model, "Report", 2).kind = Some(v1::r#type::Kind::Named(reference));
        let source = module(&model, "open.demo");
        assert_eq!(
            source.contains("object.flags = pack_veh_other_Thing(value.flags);"),
            checked,
            "{source}"
        );
        assert_eq!(
            source.contains("function pack_veh_other_Thing(value: veh_other.Thing): number {"),
            checked,
            "{source}"
        );
    }
}

/// The model of the fixture `tests/fixtures/codec-strict`, package
/// `strict.demo`.
fn strict_model() -> v1::Model {
    let mut db = ridl_core::RidlDatabase::default();
    let entry = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/codec-strict");
    let output = ridlc::compile_workspace(&mut db, &entry)
        .unwrap_or_else(|error| panic!("load {}: {error}", entry.display()));
    assert!(
        output
            .diagnostics
            .iter()
            .all(|diagnostic| diagnostic.code.as_str() == "TYPL-406"),
        "the fixture must compile with no error, got: {:?}",
        output.diagnostics,
    );
    let package = output
        .checked
        .iter()
        .find(|checked| checked.ir.name == "strict.demo")
        .expect("the fixture declares strict.demo")
        .ir
        .clone();
    codegen::lower(&package, &[&output.std_ir])
}

/// A strict enum and a strict enum set unpack through a function that throws
/// a `RuleError` with the `variant` rule, in every position a type can stand.
#[test]
fn the_strict_codec_module() {
    let source = module(&strict_model(), "strict.demo");
    assert!(
        source.contains("function unpackDtcStatus(raw: number): t.DtcStatus {"),
        "a strict enum must unpack through a checking function, got:\n{source}"
    );
    assert!(
        source.contains("throw new RuleError(\"variant\""),
        "a strict value must be refused with the variant rule, got:\n{source}"
    );
    assert!(
        source.contains("function unpackFlags(value: number): t.Flags {"),
        "a narrow strict set must check its declared bits, got:\n{source}"
    );
    assert!(
        source.contains("function unpackWideFlags(value: bigint): t.WideFlags {"),
        "a wide strict set must check its declared bits, got:\n{source}"
    );
    assert!(
        !source.contains("Number(object.") && !source.contains("Number(element)"),
        "no strict enum may be read by an unchecked cast, got:\n{source}"
    );
    assert!(
        source.contains("unpackDtcStatus(fb.DtcStatusBox"),
        "a strict enum payload must unpack through the checking function, got:\n{source}"
    );
    insta::assert_snapshot!("strict", source);
}

/// A field of a strict enum set of another package is checked against the
/// declared bits through a function of the module.
#[test]
fn a_foreign_strict_enum_set_is_checked_against_its_bits() {
    let mut model = strict_model();
    let reference = foreign_thing(
        &mut model,
        v1::declaration::Kind::EnumSet(v1::EnumSet {
            open: false,
            width: v1::IntWidth::U8 as i32,
            declared_mask: 0b101,
            ..Default::default()
        }),
    );
    field(&mut model, "Report", 2).kind = Some(v1::r#type::Kind::Named(reference));
    let source = module(&model, "strict.demo");
    assert!(
        source.contains("function unpack_veh_other_Thing(value: number): veh_other.Thing {"),
        "{source}"
    );
    assert!(source.contains("(value & ~5) !== 0"), "{source}");
    assert!(
        source.contains("flags: unpack_veh_other_Thing(object.flags)"),
        "{source}"
    );
}

/// A foreign enum set `name` of `package`, with a one-byte width.
fn foreign_set(
    model: &mut v1::Model,
    package: &str,
    name: &str,
    open: bool,
    mask: i64,
) -> v1::TypeRef {
    let index = model.foreign.len() as u32;
    model.foreign.push(v1::ForeignDeclaration {
        package: package.to_string(),
        declaration: Some(v1::Declaration {
            name: Some(v1::Spellings {
                declared: name.to_string(),
                ..Default::default()
            }),
            visibility: v1::Visibility::Public as i32,
            kind: Some(v1::declaration::Kind::EnumSet(v1::EnumSet {
                open,
                width: v1::IntWidth::U8 as i32,
                declared_mask: mask,
                ..Default::default()
            })),
            ..Default::default()
        }),
    });
    v1::TypeRef {
        reference: format!("{package}.{name}"),
        resolved: true,
        package: package.to_string(),
        foreign: true,
        index,
        kind: v1::DeclKind::Unspecified as i32,
    }
}

/// The model of a package `only` with one struct, `Holder`, of two fields, and
/// no enum or enum set of its own.
fn holder_model() -> v1::Model {
    let output = ridlc::compile(
        "only.ridl",
        "package only\n\n/// A struct.\nstruct Holder {\n  /// A value.\n  a : integer [0..9]\n  /// A value.\n  b : integer [0..9]\n}\n",
    );
    codegen::lower(&output.package, &[])
}

/// A module whose only enum reach is a strict enum set of another package
/// still exports `RuleError`, because the checking function throws it.
#[test]
fn a_foreign_strict_set_alone_exports_the_rule_error() {
    let mut model = holder_model();
    let reference = foreign_set(&mut model, "veh.other", "Thing", false, 1);
    field(&mut model, "Holder", 0).kind = Some(v1::r#type::Kind::Named(reference));
    let source = module(&model, "only");
    assert!(
        source.contains("export class RuleError extends globalThis.RangeError {"),
        "{source}"
    );
    assert!(
        source.contains("function unpack_veh_other_Thing(value: number): veh_other.Thing {"),
        "{source}"
    );
}

/// Two sets of other packages whose alias and name spell one function name
/// are refused, for a strict set and for an open set.
#[test]
fn two_foreign_sets_that_spell_one_function_are_refused() {
    for open in [false, true] {
        let mut model = holder_model();
        let first = foreign_set(&mut model, "veh.body", "door_flags", open, 1);
        let second = foreign_set(&mut model, "veh.body.door", "flags", open, 1);
        field(&mut model, "Holder", 0).kind = Some(v1::r#type::Kind::Named(first));
        field(&mut model, "Holder", 1).kind = Some(v1::r#type::Kind::Named(second));
        assert_eq!(
            refusal(&model),
            "`veh.body.door_flags` in package `only` collides with `veh.body.door.flags`, which the codec module also declares"
        );
    }
}

/// `RuleError` is a name of the file whenever a strict enum is reached, so an
/// interface of that name is refused.
#[test]
fn an_interface_named_rule_error_beside_a_strict_enum_is_refused() {
    let mut model = strict_model();
    interface(&mut model, "Control").identity =
        Some(v1::interface::Identity::Declared(v1::Spellings {
            declared: "RuleError".to_string(),
            ..Default::default()
        }));
    assert_eq!(
        refusal(&model),
        "`RuleError` in package `strict.demo` collides with `RuleError`, which the codec module also declares"
    );
}

/// The unpack function of a strict enum is a name of the file, so an
/// interface of that name is refused.
#[test]
fn an_interface_named_as_the_unpack_of_a_strict_enum_is_refused() {
    let mut model = strict_model();
    interface(&mut model, "Control").identity =
        Some(v1::interface::Identity::Declared(v1::Spellings {
            declared: "unpackDtcStatus".to_string(),
            ..Default::default()
        }));
    assert_eq!(
        refusal(&model),
        "`unpackDtcStatus` in package `strict.demo` collides with `DtcStatus`, which the codec module also declares"
    );
}

/// An enum with no zero member is held as `T | null` by `flatc`, so its
/// unpack reports a value the buffer leaves out as absent; an enum with a zero
/// member never receives `null`.
#[test]
fn a_strict_enum_with_no_zero_member_reports_an_absent_value() {
    let source = module(&strict_model(), "strict.demo");
    assert!(
        source.contains("function unpackMode(raw: number | null): t.Mode {"),
        "{source}"
    );
    assert!(
        source.contains("raw === null ? absent(\"strict.demo.Mode\", \"value\") : raw"),
        "{source}"
    );
    assert!(
        source.contains("function unpackDtcStatus(raw: number): t.DtcStatus {"),
        "{source}"
    );
}

/// A module whose only enum reach is an open enum set of another package
/// still exports `RuleError`, because the width check throws it.
#[test]
fn a_foreign_open_set_alone_exports_the_rule_error() {
    let mut model = holder_model();
    let reference = foreign_set(&mut model, "veh.other", "Thing", true, 1);
    field(&mut model, "Holder", 0).kind = Some(v1::r#type::Kind::Named(reference));
    let source = module(&model, "only");
    assert!(
        source.contains("export class RuleError extends globalThis.RangeError {"),
        "{source}"
    );
    assert!(
        source.contains("function pack_veh_other_Thing(value: veh_other.Thing): number {"),
        "{source}"
    );
}

/// Two foreign sets of one name in two packages each get a function with
/// the mask of their own declaration.
#[test]
fn foreign_sets_of_one_name_get_a_function_and_a_mask_each() {
    let mut model = holder_model();
    let first = foreign_set(&mut model, "veh.a", "Flags", false, 0b1);
    let second = foreign_set(&mut model, "veh.b", "Flags", false, 0b110);
    field(&mut model, "Holder", 0).kind = Some(v1::r#type::Kind::Named(first));
    field(&mut model, "Holder", 1).kind = Some(v1::r#type::Kind::Named(second));
    let source = module(&model, "only");
    assert!(
        source.contains(
            "function unpack_veh_a_Flags(value: number): veh_a.Flags {\n  if ((value & ~1) !== 0) {"
        ),
        "{source}"
    );
    assert!(
        source.contains(
            "function unpack_veh_b_Flags(value: number): veh_b.Flags {\n  if ((value & ~6) !== 0) {"
        ),
        "{source}"
    );
}

/// The model of a package with an interface named `RuleError` and no enum.
fn rule_error_model(declarations: &str, extra: &str) -> v1::Model {
    let text = format!(
        "package only\n\n{declarations}/// A struct.\nstruct Holder {{\n  /// A value.\n  a : integer [0..9]\n{extra}}}\n\n/// An interface.\ninterface RuleError {{\n  /// Sends.\n  command send(holder: Holder) @[..50ms]\n}}\n"
    );
    let output = ridlc::compile("only.ridl", &text);
    codegen::lower(&output.package, &[])
}

/// `RuleError` is reserved only when the module reaches an enum or an enum
/// set: without one, the module has no such class and an interface may take
/// the name.
#[test]
fn rule_error_is_not_reserved_without_an_enum() {
    let source = module(&rule_error_model("", ""), "only");
    assert!(source.contains("export const RuleError = {"), "{source}");
    assert!(!source.contains("class RuleError "), "{source}");
}

/// A no-zero strict enum reached only as a payload root, or only as a map
/// value, still gets the `absent` function its unpack calls.
#[test]
fn a_strict_enum_reached_alone_emits_the_absent_function() {
    let root = ridlc::compile(
        "only.ridl",
        "package only\n\n/// An enum.\nenum Mode {\n  LOW = 1\n  HIGH = 2\n}\n",
    );
    let root = module(&codegen::lower(&root.package, &[]), "only");
    assert!(root.contains("absent(\"only.Mode\", \"value\")"), "{root}");
    assert!(
        root.contains("function absent(type: string, field: string): never {"),
        "{root}"
    );

    let map = ridlc::compile(
        "only.ridl",
        "package only\n\n/// An enum.\ninternal enum Mode {\n  LOW = 1\n  HIGH = 2\n}\n\n/// A key.\ntype Key : string [0..8]\n\n/// A struct.\nstruct Holder {\n  /// A map.\n  table : [Key : Mode; 0..3]\n}\n",
    );
    let map = module(&codegen::lower(&map.package, &[]), "only");
    assert!(map.contains("unpackMode(entry.value)"), "{map}");
    assert!(
        map.contains("function absent(type: string, field: string): never {"),
        "{map}"
    );
}

/// `RuleError` is reserved when the module reaches an open enum, so an
/// interface of that name is refused there too.
#[test]
fn an_interface_named_rule_error_beside_an_open_enum_is_refused() {
    let model = rule_error_model(
        "/// An open enum.\nopen enum Kind {\n  /// A.\n  A = 1\n}\n\n",
        "  /// A kind.\n  kind : Kind\n",
    );
    assert_eq!(
        refusal(&model),
        "`RuleError` in package `only` collides with `RuleError`, which the codec module also declares"
    );
}

/// Two open sets of other packages that share a name but not a width each get
/// a `pack_<alias>_<Name>` with the width check of their own declaration.
#[test]
fn foreign_open_sets_of_one_name_check_their_own_width() {
    let mut model = holder_model();
    let first = foreign_set(&mut model, "veh.a", "Flags", true, 1);
    let second = foreign_set(&mut model, "veh.b", "Flags", true, 1);
    for (index, width) in [(0, v1::IntWidth::U8), (1, v1::IntWidth::U16)] {
        let Some(v1::declaration::Kind::EnumSet(shape)) = model.foreign[index]
            .declaration
            .as_mut()
            .and_then(|declaration| declaration.kind.as_mut())
        else {
            panic!("the foreign declaration is an enum set");
        };
        shape.width = width as i32;
    }
    field(&mut model, "Holder", 0).kind = Some(v1::r#type::Kind::Named(first));
    field(&mut model, "Holder", 1).kind = Some(v1::r#type::Kind::Named(second));
    let source = module(&model, "only");
    assert!(
        source.contains("function pack_veh_a_Flags(value: veh_a.Flags): number {\n  if (!globalThis.Number.isInteger(value) || value < 0 || value > 255) {"),
        "{source}"
    );
    assert!(
        source.contains("function pack_veh_b_Flags(value: veh_b.Flags): number {\n  if (!globalThis.Number.isInteger(value) || value < 0 || value > 65535) {"),
        "{source}"
    );
}

/// The stream fixture is compiled through the manifest so limits reach the model.
fn streams_model() -> v1::Model {
    let mut db = ridl_core::RidlDatabase::default();
    let entry = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/codec-streams");
    let output = ridlc::compile_workspace(&mut db, &entry).expect("load stream fixture");
    assert!(
        output
            .diagnostics
            .iter()
            .all(|d| d.severity != ridl_core::diag::Severity::Error),
        "{:?}",
        output.diagnostics
    );
    let package = &output
        .checked
        .iter()
        .find(|p| p.ir.name == "streams.demo")
        .unwrap()
        .ir;
    codegen::lower(package, &[&output.std_ir])
}

fn stream_member_mut<'a>(model: &'a mut v1::Model, member: &str) -> &'a mut v1::Interaction {
    model
        .interfaces
        .iter_mut()
        .flat_map(|i| &mut i.slots)
        .find_map(|slot| match &mut slot.occupant {
            Some(v1::interaction_slot::Occupant::Interaction(i))
                if i.name.as_ref().unwrap().declared == member =>
            {
                Some(i)
            }
            _ => None,
        })
        .expect("stream member")
}

/// The methods of the client classes of `source` that return a reply stream:
/// `<Interface>.<member>` with the element type. An upload method returns an
/// object, so it is not among them.
fn reply_stream_methods(source: &str) -> BTreeMap<String, String> {
    let mut methods = BTreeMap::new();
    let mut class = None;
    for line in source.lines() {
        if let Some(rest) = line.strip_prefix("export class ") {
            class = rest
                .strip_suffix("Client {")
                .map(std::string::ToString::to_string);
        } else if line == "}" {
            class = None;
        } else if let Some(class) = &class
            && let Some(rest) = line.strip_prefix("  ")
            && let Some((member, rest)) = rest.split_once('(')
            && let Some((_, ty)) = rest.split_once("): globalThis.ReadableStream<")
            && let Some(ty) = ty.strip_suffix("> {")
        {
            methods.insert(format!("{class}.{member}"), ty.to_string());
        }
    }
    methods
}

#[test]
fn stream_reply_exports_match_model() {
    let model = streams_model();
    let source = module(&model, "streams.demo");
    // This independent list includes every live reply-only stream and no upload.
    let expected = [
        ("Feed.scalars", "t.Count"),
        ("Feed.structs", "t.Chunk"),
        ("Feed.unions", "t.Choice"),
        ("Feed.statuses", "t.StatusValue"),
        ("Feed.data", "t.Data"),
        ("Feed.labels", "t.Text"),
        ("Feed.readBytes", "globalThis.Uint8Array"),
        ("Feed.text", "string"),
        ("Feed.zero", "globalThis.Uint8Array"),
        ("Feed.fetch", "globalThis.Uint8Array"),
        ("Other.fetch", "globalThis.Uint8Array"),
        ("session.fetch", "globalThis.Uint8Array"),
        ("opts.fetch", "globalThis.Uint8Array"),
        ("entry.fetch", "globalThis.Uint8Array"),
        ("args.fetch", "globalThis.Uint8Array"),
        ("raw.fetch", "globalThis.Uint8Array"),
        ("element.fetch", "t.Chunk"),
        ("requestType.fetch", "globalThis.Uint8Array"),
        ("elementType.fetch", "t.Chunk"),
        ("streamEntry.fetch", "globalThis.Uint8Array"),
        ("streamEntry1.fetch", "globalThis.Uint8Array"),
    ];
    assert_eq!(
        reply_stream_methods(&source),
        expected
            .iter()
            .map(|(name, ty)| (name.to_string(), ty.to_string()))
            .collect()
    );
    assert!(
        !source.contains("export function Feed_"),
        "a stream is a method of the client, not a function"
    );
    for interface in &model.interfaces {
        for slot in &interface.slots {
            let Some(v1::interaction_slot::Occupant::Interaction(i)) = &slot.occupant else {
                continue;
            };
            if i.streams.len() != 1 || i.streams[0].no != 0 {
                continue;
            }
            let name = &i.name.as_ref().unwrap().declared;
            let v1::interface::Identity::Declared(interface_name) =
                interface.identity.as_ref().unwrap()
            else {
                continue;
            };
            let table_start = source
                .find(&format!("export const {} = {{", interface_name.declared))
                .unwrap();
            let entry = source[table_start..]
                .lines()
                .find(|line| line.starts_with(&format!("  {name}: {{")))
                .unwrap();
            assert!(
                entry.contains(&format!(
                    "iface: {}, ord: {}, kind: \"query\"",
                    interface.number, slot.ordinal
                )),
                "{entry}"
            );
            assert!(entry.contains("streams: [{ no: 0, form:"), "{entry}");
        }
    }
    assert!(!source.contains("ridl-transport-ws"));
    insta::assert_snapshot!("streams", source);
}

#[test]
fn stream_tables_keep_limits_and_roles() {
    let source = module(&streams_model(), "streams.demo");
    let entry = source
        .lines()
        .find(|line| line.starts_with("  readBytes: {"))
        .expect("stream entry");
    assert!(entry.contains("limit: 512"), "{entry}");
    assert!(
        entry.contains("request: codecCount") && entry.contains("form: \"bytes\""),
        "{entry}"
    );
    assert!(!entry.contains("reply:"), "{entry}");
    let entry = source
        .lines()
        .find(|line| line.starts_with("  structs: {"))
        .unwrap();
    assert!(
        entry.contains("element: codecChunk") && !entry.contains("reply:"),
        "{entry}"
    );
    let entry = source
        .lines()
        .find(|line| line.starts_with("  latest: {"))
        .unwrap();
    assert!(
        entry.contains("reply: codecCount") && !entry.contains("streams:"),
        "{entry}"
    );
    let output = ridlc::compile(
        "raw.ridl",
        "package raw.only\ninterface Raw { query fetch(): <bytes> @[..50ms] }",
    );
    let raw = module(&codegen::lower(&output.package, &[]), "raw.only");
    assert!(raw.contains("export class RawClient {"), "{raw}");
    assert!(raw.contains("\n  fetch("), "{raw}");
    assert!(
        !raw.contains("* as t from"),
        "induced requests use no domain namespace: {raw}"
    );
    // The induced empty request has a flatc table, so this barrel does exist.
    assert!(raw.contains("import * as fb from \"./raw/only.js\""));
}

#[test]
fn stream_names_and_unsupported_shapes_are_explicit() {
    let mut model = streams_model();
    let v1::interaction::Shape::Query(q) = stream_member_mut(&mut model, "unions")
        .shape
        .as_mut()
        .unwrap()
    else {
        panic!()
    };
    q.params[2].r#type.as_mut().unwrap().optional = true;
    let tuple = q.request_tuple.as_ref().unwrap().index as usize;
    model.tuples[tuple].fields[2]
        .r#type
        .as_mut()
        .unwrap()
        .optional = true;
    let source = module(&model, "streams.demo");
    for (member, reason) in [
        ("uploadFallible", "inline fallible replies have no codec"),
        ("multiple", "multiple parameter streams are not supported"),
    ] {
        assert!(
            source.contains(&format!("// {member} has no entry: {reason}")),
            "{source}"
        );
        assert!(!source.contains(&format!("\n  {member}(")));
        assert!(!source.contains(&format!("  {member}: {{")));
        assert!(
            source.contains(&format!("// {member} has no method: {reason}")),
            "{source}"
        );
    }
    assert!(
        source.contains(
            "session: t.Count, session1: t.Count, opts1: t.Count | undefined, opts?: globalThis.Partial<globalThis.Omit<$rt.CallOptions, \"signal\">>"
        ),
        "{source}"
    );
    let mut model = streams_model();
    model.interfaces[1].identity = Some(v1::interface::Identity::Declared(v1::Spellings {
        declared: "decodeStream".into(),
        ..Default::default()
    }));
    let source = module(&model, "streams.demo");
    assert!(source.contains("$rt.decodeStream("), "{source}");
    assert!(source.contains("export const decodeStream = {"), "{source}");
}

#[test]
fn generated_stream_docs_render_model_contract() {
    let mut model = streams_model();
    let i = stream_member_mut(&mut model, "structs");
    // Inject canonical model data to isolate rendering from parser behavior.
    i.doc = "Reads Count.".into();
    i.links = vec![v1::DocLink {
        offset: 6,
        len: 5,
        target: "streams.demo.Count".into(),
        ..Default::default()
    }];
    i.rules = vec![v1::Rule {
        text: "response bound <= 50000 us".into(),
        ..Default::default()
    }];
    i.since = vec!["1.2.0".into()];
    i.deprecated = Some("Use scalars.".into());
    let v1::interaction::Shape::Query(q) = i.shape.as_mut().unwrap() else {
        panic!()
    };
    q.params[0].doc = "The first Count.".into();
    q.params[0].links = vec![v1::DocLink {
        offset: 10,
        len: 5,
        target: "streams.demo.Count".into(),
        ..Default::default()
    }];
    let source = module(&model, "streams.demo");
    let signature = source.find("\n  structs(").expect("callable");
    let start = source[..signature].rfind("/**").unwrap();
    let doc = &source[start..signature];
    for expected in [
        "Reads {@link t.Count}.",
        "@remarks",
        "Rules:",
        "response bound <= 50000 us",
        "@since 1.2.0",
        "@deprecated Use scalars.",
        "@param seed - The first {@link t.Count}.",
    ] {
        assert!(doc.contains(expected), "missing {expected}: {doc}");
    }
    assert!(
        !doc.contains("github.com") && !doc.contains("rejects") && !doc.contains("range 0"),
        "{doc}"
    );
    let sig = source.find("\n  unions(").unwrap();
    let start = source[..sig].rfind("/**").unwrap();
    assert!(source[start..sig].contains("@param session - The session number."));
    assert!(source[start..sig].contains("@param opts1 - A selection."));
    // A codec with only an induced request has no imported domain namespace.
    let mut model = streams_model();
    let i = stream_member_mut(&mut model, "text");
    i.doc = "Reads Count.".into();
    i.links = vec![v1::DocLink {
        offset: 6,
        len: 5,
        target: "streams.demo.Count".into(),
        ..Default::default()
    }];
    let v1::interaction::Shape::Query(q) = i.shape.as_ref().unwrap() else {
        panic!()
    };
    let tuple = q.request_tuple.as_ref().unwrap().index;
    model.interfaces.truncate(1);
    model.interfaces[0].slots.retain(|slot| matches!(&slot.occupant,
        Some(v1::interaction_slot::Occupant::Interaction(i)) if i.name.as_ref().unwrap().declared == "text"));
    model
        .flatbuffers
        .as_mut()
        .unwrap()
        .roots
        .retain(|r| r.tuple == Some(tuple));
    let source = module(&model, "streams.demo");
    assert!(!source.contains("* as t from"));
    assert!(source.contains("Reads `streams.demo.Count`."), "{source}");
}

#[test]
fn stream_codec_limits_and_malformed_metadata_are_explicit() {
    let mut model = streams_model();
    let root = model
        .declarations
        .iter()
        .position(|d| d.name.as_ref().unwrap().declared == "Count")
        .unwrap();
    model
        .flatbuffers
        .as_mut()
        .unwrap()
        .roots
        .iter_mut()
        .filter(|r| r.tuple.is_none() && r.declaration as usize == root)
        .for_each(|r| r.bound = None);
    let source = module(&model, "streams.demo");
    assert!(
        source.contains(
            "// scalars has no entry: streams.demo.Count has no finite FlatBuffers bound"
        ),
        "{source}"
    );
    assert!(!source.contains("\n  scalars("));
    // Omitting the only stream must not leave unused request codec constants.
    let scalar_slot = model.interfaces[0].slots.iter().find(|slot| matches!(&slot.occupant,
        Some(v1::interaction_slot::Occupant::Interaction(i)) if i.name.as_ref().unwrap().declared == "scalars")).unwrap().clone();
    model.interfaces.truncate(1);
    model.interfaces[0].slots = vec![scalar_slot];
    let omitted = module(&model, "streams.demo");
    assert!(
        !omitted.contains("const codecFeedScalarsParams"),
        "{omitted}"
    );
    let mut model = streams_model();
    stream_member_mut(&mut model, "scalars").streams[0].form = v1::StreamForm::Unspecified as i32;
    assert!(refusal(&model).contains("malformed codegen model"));
    let mut model = streams_model();
    stream_member_mut(&mut model, "scalars").streams[0].element = None;
    assert!(refusal(&model).contains("malformed codegen model"));
    let mut model = streams_model();
    stream_member_mut(&mut model, "scalars").streams[0].no = 2;
    assert!(refusal(&model).contains("malformed codegen model"));
    let mut model = streams_model();
    let stream = stream_member_mut(&mut model, "scalars").streams[0].clone();
    stream_member_mut(&mut model, "scalars")
        .streams
        .push(stream);
    assert!(refusal(&model).contains("malformed codegen model"));
    for kind in [
        v1::declaration::Kind::Struct(v1::Struct::default()),
        v1::declaration::Kind::Union(v1::Union::default()),
        v1::declaration::Kind::Enum(v1::Enum::default()),
    ] {
        let mut model = streams_model();
        let reference = foreign_thing(&mut model, kind);
        stream_member_mut(&mut model, "scalars").streams[0].element = Some(reference);
        let error = refusal(&model);
        assert!(
            error.contains("veh.other.Thing") && error.contains("another package"),
            "{error}"
        );
    }
    for kind in [
        v1::declaration::Kind::Scalar(v1::Scalar::default()),
        v1::declaration::Kind::EnumSet(v1::EnumSet {
            width: v1::IntWidth::U8 as i32,
            ..Default::default()
        }),
    ] {
        let mut model = streams_model();
        let reference = foreign_thing(&mut model, kind);
        stream_member_mut(&mut model, "scalars").streams[0].element = Some(reference);
        let source = module(&model, "streams.demo");
        assert!(
            source.contains("element: codecVehOtherThing")
                && source.contains("import * as veh_other_codec"),
            "{source}"
        );
    }
    let mut model = streams_model();
    model.declarations[root].visibility = v1::Visibility::Internal as i32;
    let error = refusal(&model);
    assert!(
        error.contains("internal") && error.contains("Count"),
        "{error}"
    );
}

// Mutation: use the bare interface table in a function, skip module-name
// reservation for the capture, or allow a parameter to shadow that capture.
#[test]
fn stream_entry_bindings_avoid_interfaces_and_parameters() {
    let source = module(&streams_model(), "streams.demo");
    let names = [
        "session",
        "opts",
        "entry",
        "args",
        "raw",
        "element",
        "requestType",
        "elementType",
        "streamEntry",
        "streamEntry1",
    ];
    for binding in source.lines().filter_map(|line| {
        line.strip_prefix("const ")?
            .split_once(" = ")
            .map(|(name, _)| name)
    }) {
        assert!(
            !names.contains(&binding),
            "module binding shadows table {binding}"
        );
    }
    let mut captures = BTreeSet::new();
    for name in names {
        let capture = source
            .lines()
            .find_map(|line| {
                line.strip_prefix("const ")?
                    .strip_suffix(&format!(" = {name}.fetch;"))
            })
            .unwrap_or_else(|| panic!("{name}.fetch needs a module capture"));
        assert!(!names.contains(&capture), "capture shadows table {capture}");
        assert!(captures.insert(capture), "duplicate capture {capture}");
        let class = source
            .split(&format!("export class {name}Client {{"))
            .nth(1)
            .unwrap()
            .split("\n}\n")
            .next()
            .unwrap();
        let method = class.split("\n  fetch(").nth(1).unwrap();
        let signature = method.lines().next().unwrap();
        assert!(!signature.contains(&format!(" {capture}:")), "{signature}");
        let body = method.split("\n  }\n").next().unwrap();
        assert!(
            body.contains(&format!("const entry = {capture};")),
            "{body}"
        );
        assert!(
            class.contains(&format!("codec.typeId({capture}.request.type)")),
            "bind resolves the request type from the capture:\n{class}"
        );
    }
}

// Mutation: scan rendered TSDoc for link syntax instead of qualifying model links.
#[test]
fn stream_docs_preserve_literal_link_text() {
    let source = r#"package literal.docs
/// A sequence number.
type Count : integer [0..100]
/// An upload interface.
interface Feed {
  /// Accepts the literal prefix `{@link Count`.
  /// Keeps `{@link Count}` literal and escapes */ safely.
  /// Also links [Count].
  command upload(
    /// Accepts `{@link Count}` and [Count].
    seed: Count,
    data: <bytes>
  ) @[..50ms]
}
"#;
    let unmatched = r#"package literal.docs
/// A sequence number.
type Count : integer [0..100]
/// An upload interface.
interface Feed {
  /// Accepts the literal prefix `{@link Count`.
  command upload(data: <Count>) @[..50ms]
}
"#;
    for input in [unmatched, source] {
        let output = ridlc::compile("literal-docs.ridl", input);
        assert!(
            output
                .diagnostics
                .iter()
                .all(|d| d.severity != ridl_core::diag::Severity::Error),
            "{:?}",
            output.diagnostics
        );
        let model = codegen::lower(&output.package, &[]);
        let generated = std::panic::catch_unwind(|| module(&model, "literal.docs"));
        assert!(
            generated.is_ok(),
            "valid literal documentation must not panic"
        );
        let source = generated.unwrap();
        let signature = source.find("\n  upload(").expect("upload method");
        let start = source[..signature].rfind("/**").unwrap();
        let doc = &source[start..signature];
        let expected: &[&str] = if input == unmatched {
            &["Accepts the literal prefix `{@link Count`."]
        } else {
            &[
                "Accepts the literal prefix `{@link Count`.",
                "Keeps `{@link Count}` literal and escapes *\\/ safely.",
                "Also links {@link t.Count}.",
                "@param seed - Accepts `{@link Count}` and {@link t.Count}.",
            ]
        };
        for expected in expected {
            assert!(doc.contains(expected), "missing {expected}: {doc}");
        }
        assert_eq!(
            doc.matches("*/").count(),
            1,
            "only the renderer closes the comment"
        );
    }
}

// Mutation: omit domain qualification for generated enumset bit objects.
#[test]
fn stream_doc_links_qualify_every_local_target_spelling() {
    let mut model = streams_model();
    // A domain declaration may have the same name as the codec namespace alias.
    let mut alias = model
        .declarations
        .iter()
        .find(|d| d.name.as_ref().unwrap().declared == "Count")
        .unwrap()
        .clone();
    alias.name.as_mut().unwrap().declared = "t".into();
    model.declarations.push(alias);
    let targets = [
        "Count",
        "Chunk",
        "Chunk.value",
        "Status",
        "Status.ACTIVE",
        "Flags",
        "Flags.READ",
    ];
    let expected = [
        "t.Count",
        "t.Chunk",
        "t.Chunk.value",
        "t.Status",
        "t.Status.ACTIVE",
        "t.Flags",
        "t.FlagsBits.READ",
    ];
    for (target, expected) in targets.into_iter().zip(expected) {
        let i = stream_member_mut(&mut model, "structs");
        i.doc = "Target.".into();
        i.links = vec![v1::DocLink {
            offset: 0,
            len: 6,
            target: format!("streams.demo.{target}"),
            ..Default::default()
        }];
        i.see = vec![v1::DocLink {
            target: format!("streams.demo.{target}"),
            ..Default::default()
        }];
        let source = module(&model, "streams.demo");
        let signature = source.find("\n  structs(").unwrap();
        let start = source[..signature].rfind("/**").unwrap();
        let doc = &source[start..signature];
        assert!(
            doc.contains(&format!("{{@link {expected}}}.")),
            "{target}: {doc}"
        );
        assert!(
            doc.contains(&format!("@see {{@link {expected}}}")),
            "{target}: {doc}"
        );
    }
}

#[test]
fn generated_upload_encodes_only_plain_arguments() {
    let source = module(&streams_model(), "streams.demo");
    for (name, ty, result) in [
        (
            "upload",
            "globalThis.Uint8Array",
            "accepted: globalThis.Promise<void>",
        ),
        (
            "uploadNamed",
            "t.Chunk",
            "accepted: globalThis.Promise<void>",
        ),
        ("uploadData", "t.Data", "accepted: globalThis.Promise<void>"),
        ("uploadText", "string", "accepted: globalThis.Promise<void>"),
        (
            "uploadChoice",
            "t.Chunk",
            "reply: globalThis.Promise<t.UploadResult>",
        ),
        (
            "uploadTuple",
            "globalThis.Uint8Array",
            "reply: globalThis.Promise<FeedUploadTupleReply>",
        ),
    ] {
        let signature = source
            .lines()
            .find(|line| line.starts_with(&format!("  {name}(")));
        assert!(signature.is_some(), "missing generated upload {name}");
        let signature = signature.unwrap();
        assert!(
            signature.contains(&format!(
                "upload: globalThis.WritableStream<{ty}>; {result}"
            )),
            "{signature}"
        );
        assert!(!signature.contains("values:"), "{signature}");
    }
    let signature = source
        .lines()
        .find(|line| line.starts_with("  uploadNamed("))
        .unwrap();
    assert!(
        signature.contains(
            "seed: t.Count, tail: t.Count, opts?: globalThis.Partial<globalThis.Omit<$rt.CallOptions, \"signal\">>"
        ),
        "{signature}"
    );
    let start = source.find("\n  uploadNamed(").unwrap();
    let doc = &source[source[..start].rfind("/**").unwrap()..start];
    for text in [
        "Receives numbered elements for {@link t.Count}.",
        "@see {@link t.Count}",
        "@param seed - The first {@link t.Count}.",
        "@param tail - The last {@link t.Count}.",
        "response within 50000 us",
    ] {
        assert!(doc.contains(text), "{doc}");
    }
    assert!(!source.contains("\n  uploadFallible("));
    assert!(
        source.contains("// uploadFallible has no entry: inline fallible replies have no codec"),
        "{source}"
    );
    assert!(
        source.contains("// uploadFallible has no method: inline fallible replies have no codec"),
        "{source}"
    );
}

/// A stream member is a method of its client class, so a stream member named
/// as a method that the class declares for another purpose is refused, and so
/// is one named as a method that another member generates. The error names
/// both sources.
///
/// Mutation: leave the stream members out of the method names that
/// `check_names` registers.
#[test]
fn a_stream_member_named_as_a_method_of_its_class_is_refused() {
    for (member, taken) in [
        ("bind", "the static method `bind`"),
        ("constructor", "the constructor"),
        ("onEvent", "the method `onEvent`"),
    ] {
        let mut model = streams_model();
        rename_member(&mut model, "Feed", "readBytes", member);
        assert_eq!(
            refusal(&model),
            format!(
                "`Feed.{member}` in package `streams.demo` collides with {taken} of the client \
                 class `FeedClient`, which the codec module also declares"
            )
        );
    }
    // The signal `newest` generates `readNewest`; the stream comes first in
    // the interface, so the signal is the member that is refused.
    let mut model = streams_model();
    rename_member(&mut model, "Feed", "readBytes", "readNewest");
    assert_eq!(
        refusal(&model),
        "`Feed.newest` in package `streams.demo` generates the method `readNewest`, which \
         collides with the method `readNewest` that `Feed.readNewest` generates in the \
         client class `FeedClient`"
    );
}

/// An interface that has only stream members still has a client class, so an
/// interface that takes the name of that class is refused, naming both.
///
/// Mutation: leave the stream members out of the test that decides whether an
/// interface has a client class.
#[test]
fn an_interface_named_as_the_client_class_of_a_stream_interface_is_refused() {
    let mut model = streams_model();
    interface(&mut model, "session").identity =
        Some(v1::interface::Identity::Declared(v1::Spellings {
            declared: "OtherClient".to_string(),
            ..Default::default()
        }));
    assert_eq!(
        refusal(&model),
        "`OtherClient` in package `streams.demo` collides with `Other client class`, which the \
         codec module also declares"
    );
}

/// The free function name `<Interface>_<member>` is not declared any more, so
/// an interface of that name is free.
///
/// Mutation: register `<Interface>_<member>` for a stream member again.
#[test]
fn an_interface_named_as_the_old_stream_function_is_free() {
    let mut model = streams_model();
    model.interfaces[1].identity = Some(v1::interface::Identity::Declared(v1::Spellings {
        declared: "Feed_uploadNamed".into(),
        ..Default::default()
    }));
    let source = module(&model, "streams.demo");
    assert!(
        source.contains("export const Feed_uploadNamed = {"),
        "{source}"
    );
    assert!(
        source.contains("export class Feed_uploadNamedClient {"),
        "{source}"
    );
}

#[test]
fn generated_duplex_functions() {
    let source = module(&streams_model(), "streams.demo");
    for (member, upload, reply) in [
        ("duplex", "globalThis.Uint8Array", "t.Chunk"),
        ("duplexNamed", "t.Chunk", "t.Chunk"),
        ("duplexText", "string", "string"),
        ("duplexBytes", "t.Chunk", "globalThis.Uint8Array"),
    ] {
        let start = source.find(&format!("\n  {member}("));
        assert!(start.is_some(), "missing duplex method {member}");
        let body = source[start.unwrap()..].split("\n  }\n").next().unwrap();
        assert!(
            body.contains(&format!(
                "upload: globalThis.WritableStream<{upload}>; stream: globalThis.ReadableStream<{reply}>"
            )),
            "{body}"
        );
        assert!(
            body.contains(
                "this.#port.queryDuplex(this.#iface, entry.ord, args, { bound: opts?.bound ?? 50 })"
            ),
            "{body}"
        );
        assert!(!body.lines().nth(1).unwrap().contains("values:"), "{body}");
        if member == "duplexNamed" {
            assert!(body.contains("{ seed: seed, tail: tail }"), "{body}");
            assert!(body.contains("encodeUpload(raw.upload"), "{body}");
            assert!(body.contains("$rt.decodeStream((bytes) => replyElement.decode(bytes), (bytes) => this.#codec.verify(replyElementType, bytes))"), "{body}");
        }
    }
    assert!(!source.contains("duplex streams are not generated yet"));
    let signature = source.find("\n  duplexNamed(").unwrap();
    let doc_start = source[..signature].rfind("/**").unwrap();
    let doc = &source[doc_start..signature];
    assert!(
        doc.contains("Exchanges numbered elements for {@link t.Count}."),
        "{doc}"
    );
    assert!(
        doc.contains("@param seed - The first {@link t.Count}."),
        "{doc}"
    );

    // A duplex-only module must discover its reply helper without a reply-only call.
    let mut model = streams_model();
    model.interfaces.truncate(1);
    model.interfaces[0].slots.retain(|slot| {
        matches!(&slot.occupant,
        Some(v1::interaction_slot::Occupant::Interaction(i))
            if i.name.as_ref().is_some_and(|n| n.declared == "duplexNamed"))
    });
    let source = module(&model, "streams.demo");
    assert!(
        source.contains("import * as $rt from \"@driftsys/ridl-runtime\";"),
        "{source}"
    );
    let v1::interaction::Shape::Query(q) = stream_member_mut(&mut model, "duplexNamed")
        .shape
        .as_mut()
        .unwrap()
    else {
        panic!()
    };
    q.params[0].name.as_mut().unwrap().declared = "replyElement".into();
    q.params[2].name.as_mut().unwrap().declared = "replyElementType".into();
    let source = module(&model, "streams.demo");
    let signature = source
        .lines()
        .find(|l| l.starts_with("  duplexNamed("))
        .unwrap();
    assert!(
        signature.contains("replyElement1: t.Count, replyElementType1: t.Count"),
        "{signature}"
    );
    let mut collision = model.interfaces[0].clone();
    collision.slots.clear();
    collision.identity = Some(v1::interface::Identity::Declared(v1::Spellings {
        declared: "decodeStream".into(),
        ..Default::default()
    }));
    model.interfaces.push(collision);
    // The runtime helper is reached through `$rt`, so the name is free.
    module(&model, "streams.demo");
}

// Mutation: omit interface-table metadata reservations from check_names.
#[test]
fn streamed_iface_member_is_refused_as_table_metadata_collision() {
    let mut model = streams_model();
    stream_member_mut(&mut model, "readBytes")
        .name
        .as_mut()
        .unwrap()
        .declared = "iface".into();
    let message = refusal(&model);
    assert!(message.contains("Feed.iface"), "{message}");
    assert!(
        message.contains("interface-table metadata key `iface`"),
        "{message}"
    );
}

// Mutation: reserve metadata names only for streamed members.
#[test]
fn plain_iface_member_is_refused_as_table_metadata_collision() {
    let output = ridlc::compile(
        "metadata.ridl",
        r#"package metadata.demo
type Count: integer [0..10]
interface Feed {
  query iface(): Count @[..50ms]
}
"#,
    );
    assert!(
        output
            .diagnostics
            .iter()
            .all(|d| d.severity != ridl_core::diag::Severity::Error),
        "{:?}",
        output.diagnostics
    );
    let message = refusal(&codegen::lower(&output.package, &[]));
    assert!(message.contains("Feed.iface"), "{message}");
    assert!(
        message.contains("interface-table metadata key `iface`"),
        "{message}"
    );
}

// Mutation: skip name registration for unsupported stream members.
#[test]
fn unsupported_streamed_iface_member_is_refused_as_table_metadata_collision() {
    let output = ridlc::compile(
        "unsupported-metadata.ridl",
        r#"package metadata.demo
interface Feed {
  command iface(a: <bytes>, b: <bytes>) @[..50ms]
}
"#,
    );
    assert!(
        output
            .diagnostics
            .iter()
            .all(|d| d.severity != ridl_core::diag::Severity::Error),
        "{:?}",
        output.diagnostics
    );
    let message = refusal(&codegen::lower(&output.package, &[]));
    assert!(message.contains("Feed.iface"), "{message}");
    assert!(
        message.contains("interface-table metadata key `iface`"),
        "{message}"
    );
}

// Mutations: link every constant, or exclude every constant from stream docs.
#[test]
fn stream_docs_do_not_link_to_omitted_bytes_constants() {
    let output = ridlc::compile(
        "constant-docs.ridl",
        r#"package constant.docs
type Block: bytes [0..10]
const DEFAULT: Block = "00"
const RAW: bytes = "01"
const LIMIT: integer = 10
interface Feed {
  /// Reads [DEFAULT], [RAW] and [LIMIT].
  query read(): <Block> @[..50ms]
}
"#,
    );
    assert!(
        output
            .diagnostics
            .iter()
            .all(|d| d.severity != ridl_core::diag::Severity::Error),
        "{:?}",
        output.diagnostics
    );
    let domain = ridl_backend_ts::generate(&output.package).unwrap().source;
    assert!(!domain.contains("export const DEFAULT"), "{domain}");
    assert!(!domain.contains("export const RAW"), "{domain}");
    assert!(domain.contains("export const LIMIT"), "{domain}");
    let source = module(&codegen::lower(&output.package, &[]), "constant.docs");
    let signature = source.find("\n  read(").unwrap();
    let start = source[..signature].rfind("/**").unwrap();
    let doc = &source[start..signature];
    assert!(
        doc.contains("Reads `constant.docs.DEFAULT`, `constant.docs.RAW` and {@link t.LIMIT}."),
        "{doc}"
    );
    assert!(!doc.contains("{@link t.RAW}"), "{doc}");
    assert!(!doc.contains("{@link t.DEFAULT}"), "{doc}");
}

/// The package and the model of the workspace at `relative`, compiled as the
/// CLI does.
fn workspace(relative: &str, package_name: &str) -> (v2::Package, v1::Model) {
    let mut db = ridl_core::RidlDatabase::default();
    let entry = Path::new(env!("CARGO_MANIFEST_DIR")).join(relative);
    let output = ridlc::compile_workspace(&mut db, &entry)
        .unwrap_or_else(|error| panic!("load {}: {error}", entry.display()));
    let package = output
        .checked
        .iter()
        .find(|checked| checked.ir.name == package_name)
        .unwrap_or_else(|| panic!("{relative} declares {package_name}"))
        .ir
        .clone();
    let model = codegen::lower(&package, &[]);
    (package, model)
}

/// The decoder calls `make<Name>Unchecked` for a named scalar exactly when the
/// domain module emits that function, and keeps the type assertion otherwise.
#[test]
fn the_decoder_calls_the_unchecked_constructor_where_the_domain_module_has_one() {
    for (relative, package_name, must_have_codec) in [
        ("../../examples/cabin", "veh.cabin", true),
        ("tests/fixtures/ctor", "ctor", false),
    ] {
        let (package, model) = workspace(relative, package_name);
        let domain = ridl_backend_ts::generate(&package)
            .expect("the domain module generates")
            .source;
        let Some(codec) = generate_codec(&model, "base").expect("the codec generates") else {
            assert!(!must_have_codec, "{package_name} has a codec module");
            continue;
        };
        let mut scalars = 0;
        for decl in &package.decls {
            let Some(v2::decl::Kind::TypeDef(_)) = &decl.kind else {
                continue;
            };
            let name = &decl.name;
            // A scalar is a payload root when the codec module decodes it.
            if !codec.source.contains(&format!("function decode{name}(")) {
                continue;
            }
            scalars += 1;
            let unchecked = domain.contains(&format!("function make{name}Unchecked("));
            assert_eq!(
                codec.source.contains(&format!("make{name}Unchecked(")),
                unchecked,
                "{name}: the decoder and the domain module disagree"
            );
            assert_eq!(
                codec.source.contains(&format!(" as t.{name};")),
                !unchecked,
                "{name}: the decoder keeps an assertion for a type with no unchecked form"
            );
        }
        assert!(
            scalars > 0,
            "{package_name} has no scalar payload to compare"
        );
    }
}

/// The model of the package `package` of the fixture directory `fixture`.
fn fixture_model(fixture: &str, package: &str) -> v1::Model {
    fixture_parts(fixture, package).0
}

/// The model and the IR package of the package `package` of the fixture
/// directory `fixture`.
fn fixture_parts(fixture: &str, package: &str) -> (v1::Model, v2::Package) {
    let mut db = ridl_core::RidlDatabase::default();
    let entry = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests/fixtures")
        .join(fixture);
    let output = ridlc::compile_workspace(&mut db, &entry)
        .unwrap_or_else(|error| panic!("load {}: {error}", entry.display()));
    assert!(
        output
            .diagnostics
            .iter()
            .all(|d| d.severity != ridl_core::diag::Severity::Error),
        "{:?}",
        output.diagnostics
    );
    let package = &output
        .checked
        .iter()
        .find(|p| p.ir.name == package)
        .expect("the fixture declares the package")
        .ir;
    (codegen::lower(package, &[&output.std_ir]), package.clone())
}

/// Asserts that every `t.init<Name>` that `codec` references is a function
/// that `domain` exports.
fn assert_inits_exist(domain: &str, codec: &str) {
    for (at, _) in codec.match_indices("t.init") {
        let before = codec[..at].chars().next_back();
        if before.is_some_and(|c| c.is_alphanumeric() || c == '_' || c == '.' || c == '$') {
            continue;
        }
        let name: String = codec[at + "t.init".len()..]
            .chars()
            .take_while(|c| c.is_alphanumeric() || *c == '_')
            .collect();
        assert!(
            domain.contains(&format!("export function init{name}(")),
            "the codec module references `t.init{name}`, which the types module does not export"
        );
    }
}

/// A module that uses a runtime value imports the namespace as a value, even
/// when no string field makes it call `checkWellFormed`: `signalCheck` throws
/// `$rt.CodecError`.
#[test]
fn a_signal_without_a_string_imports_the_runtime_as_a_value() {
    let source = module(
        &fixture_model("codec-bare-signal", "bare.gauge"),
        "bare.gauge",
    );
    assert!(
        source.contains("import * as $rt from \"@driftsys/ridl-runtime\";"),
        "{source}"
    );
    assert!(!source.contains("import type * as $rt"), "{source}");
    assert!(!source.contains("$rt.checkWellFormed("), "{source}");
    assert!(source.contains("new $rt.CodecError("), "{source}");
}

/// The same for a stream: the methods verify with the runtime and throw its
/// `CallError`. An interface named like a runtime stream type is free.
#[test]
fn a_stream_without_a_string_imports_the_runtime_as_a_value() {
    let source = module(
        &fixture_model("codec-bare-stream", "bare.feed"),
        "bare.feed",
    );
    assert!(
        source.contains("import * as $rt from \"@driftsys/ridl-runtime\";"),
        "{source}"
    );
    assert!(!source.contains("import type * as $rt"), "{source}");
    assert!(!source.contains("$rt.checkWellFormed("), "{source}");
    assert!(source.contains("$rt.encodeRequest("), "{source}");
    assert!(source.contains("export const StreamError = {"), "{source}");
    assert!(
        source.contains("export const StreamSession = {"),
        "{source}"
    );
    assert!(
        source.contains("export class StreamSessionClient {"),
        "{source}"
    );
    assert!(
        source.contains("static bind<P extends $rt.StreamCaller>("),
        "a stream-only interface needs the stream port:\n{source}"
    );
}

#[test]
fn an_inline_tuple_doc_uses_the_service_global_name() {
    let output = ridlc::compile(
        "global.ridl",
        "package veh.cluster\ntype Level: integer [0..100]\nservice HvacCabin { query getClimate(): Level @[..1s] }\n",
    );
    assert!(
        output
            .diagnostics
            .iter()
            .all(|d| d.severity != ridl_core::diag::Severity::Error),
        "{:?}",
        output.diagnostics
    );
    let source = module(&codegen::lower(&output.package, &[]), "veh.cluster");
    assert!(
        source.contains("/** The induced tuple of `veh.cluster.HvacCabin.getClimate`. */"),
        "{source}"
    );
}

/// Every client class of `source` as its name and its text from the line
/// `export class <Name>Client {` up to, and not including, the closing brace of
/// the class.
fn client_classes(source: &str) -> Vec<(String, String)> {
    let mut classes = Vec::new();
    let mut lines = source.lines().peekable();
    while let Some(line) = lines.next() {
        let Some(name) = line
            .strip_prefix("export class ")
            .and_then(|rest| rest.strip_suffix("Client {"))
        else {
            continue;
        };
        let mut body = String::from(line);
        body.push('\n');
        for next in lines.by_ref() {
            if next == "}" {
                break;
            }
            body.push_str(next);
            body.push('\n');
        }
        classes.push((name.to_string(), body));
    }
    classes
}

#[test]
fn client_methods_address_the_port_with_the_held_interface_number() {
    let modules = [
        ("cabin", module(&cabin_model(), "veh.cabin")),
        ("common", module(&common_model(), "veh.common")),
        ("open", module(&open_model(), "open.demo")),
        ("strict", module(&strict_model(), "strict.demo")),
        ("streams", module(&streams_model(), "streams.demo")),
        ("nested", module(&nested_model(), "nested.demo")),
    ];
    let mut checked = 0;
    for (label, source) in &modules {
        for (name, body) in client_classes(source) {
            checked += 1;
            let class = format!("{name}Client");
            assert!(
                body.contains("  readonly #iface: number;\n"),
                "{label}: {class} must declare its interface number:\n{body}"
            );
            assert!(
                body.contains("codec: $rt.Codec, $iface: number) {\n")
                    && body.contains("    this.#iface = $iface;\n"),
                "{label}: {class} must take and store its interface number:\n{body}"
            );
            let start = body
                .find("private constructor")
                .unwrap_or_else(|| panic!("{label}: {class} has no constructor"));
            let after = &body[start..];
            // `bind` passes the interface's own number; no other line reads a
            // member table's `iface`.
            let bind = format!("const client = new {class}(port, codec, $table_{name}.iface);");
            assert!(
                after.contains(&bind),
                "{label}: bind of {class} must pass the interface number:\n{after}"
            );
            let rest = after.replacen(&format!("$table_{name}.iface"), "", 1);
            assert!(
                !rest.contains(".iface"),
                "{label}: {class} reads a member table's interface number:\n{after}"
            );
            for (at, _) in after.match_indices("this.#port.") {
                let call = &after[at + "this.#port.".len()..];
                let open = call.find('(').expect("a port call has an argument list");
                assert!(
                    call[open + 1..].starts_with("this.#iface,"),
                    "{label}: a port call of {class} must pass this.#iface first: {}",
                    &call[..call.find('\n').unwrap_or(call.len())]
                );
            }
            // A check of the interface's own signal is registered under the
            // held number; a check of a nested signal under the instance's
            // number, which the loop variable `$number` holds.
            for (at, _) in after.match_indices("checkWith(") {
                let call = &after[at..];
                assert!(
                    call.starts_with("checkWith(client.#iface, ")
                        || call.starts_with("checkWith($number, "),
                    "{label}: a check registration of {class} must use client.#iface or an instance number: {}",
                    &call[..call.find('\n').unwrap_or(call.len())]
                );
            }
        }
    }
    assert!(checked >= 6, "the fixtures must hold client classes");
}

/// The source of a package whose interfaces are named as a parameter or a
/// local of `bind`, each with a signal and a query.
const SHADOWING_SOURCE: &str = "package veh.shadow\n\
type Level: integer [0..100]\n\
interface client { signal level: Level @10ms\n query ask(): Level @[..200ms] }\n\
interface port { signal level: Level @10ms\n query ask(): Level @[..200ms] }\n\
interface codec { signal level: Level @10ms\n query ask(): Level @[..200ms] }\n";

#[test]
fn bind_reads_the_interface_table_under_a_name_no_parameter_can_shadow() {
    let output = ridlc::compile("shadow.ridl", SHADOWING_SOURCE);
    assert!(
        output
            .diagnostics
            .iter()
            .all(|d| d.severity != ridl_core::diag::Severity::Error),
        "{:?}",
        output.diagnostics
    );
    let source = module(&codegen::lower(&output.package, &[]), "veh.shadow");
    for name in ["client", "port", "codec"] {
        assert!(
            source.contains(&format!("\nconst $table_{name} = {name};\n")),
            "{source}"
        );
        assert!(
            source.contains(&format!(
                "const client = new {name}Client(port, codec, $table_{name}.iface);"
            )),
            "{source}"
        );
        assert!(
            source.contains(&format!("signalCheck(codec, $table_{name}.level, ")),
            "{source}"
        );
    }
    // `bind` never names a table by the bare interface name.
    for (name, body) in client_classes(&source) {
        let bind = &body[body.find("static bind").expect("bind")..];
        let bind = &bind[..bind.find("\n  }\n").expect("end of bind")];
        let rest = bind.replace(&format!("$table_{name}."), "");
        for member in ["iface", "level", "ask"] {
            assert!(!rest.contains(&format!("{name}.{member}")), "{bind}");
        }
    }
}

/// The model of the fixture `tests/fixtures/codec-nested`, package
/// `nested.demo`, whose `interfaces.lock` numbers `slots` out of index order.
fn nested_model() -> v1::Model {
    let mut db = ridl_core::RidlDatabase::default();
    let entry = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/codec-nested");
    let output = ridlc::compile_workspace(&mut db, &entry)
        .unwrap_or_else(|error| panic!("load {}: {error}", entry.display()));
    assert!(
        output
            .diagnostics
            .iter()
            .all(|diagnostic| diagnostic.severity != ridl_core::diag::Severity::Error),
        "the fixture must compile with no error, got: {:?}",
        output.diagnostics,
    );
    let package = output
        .checked
        .iter()
        .find(|checked| checked.ir.name == "nested.demo")
        .expect("the fixture declares nested.demo")
        .ir
        .clone();
    codegen::lower(&package, &[])
}

/// The text of the client class `name` in `source`, from its declaration to
/// its closing brace.
fn class_text<'a>(source: &'a str, name: &str) -> &'a str {
    let start = source
        .find(&format!("export class {name} {{"))
        .unwrap_or_else(|| panic!("no class {name} in:\n{source}"));
    let rest = &source[start..];
    &rest[..rest.find("\n}\n").expect("the class ends") + 3]
}

/// The nested slot `member` of the interface `name` of `model`.
fn nested_slot<'a>(model: &'a v1::Model, name: &str, member: &str) -> &'a v1::NestedSlot {
    model
        .interfaces
        .iter()
        .filter(|interface| {
            matches!(&interface.identity, Some(v1::interface::Identity::Declared(spelled)) if spelled.declared == name)
        })
        .flat_map(|interface| &interface.slots)
        .find_map(|slot| match &slot.occupant {
            Some(v1::interaction_slot::Occupant::Nested(nested))
                if nested.name.as_ref().map(|n| n.declared.as_str()) == Some(member) =>
            {
                Some(nested)
            }
            _ => None,
        })
        .unwrap_or_else(|| panic!("{name} nests {member}"))
}

#[test]
fn the_nested_codec_module() {
    insta::assert_snapshot!("nested", module(&nested_model(), "nested.demo"));
}

/// The instance numbers of a nested entry are the model's, in index order. The
/// fixture's lock numbers `slots` as 12, 11, 10, 14: neither contiguous nor
/// ascending, so an emitter that sorts or computes the numbers is caught.
///
/// Mutation: write the numbers in ascending order.
#[test]
fn a_nested_entry_lists_the_instance_numbers_of_the_model() {
    let model = nested_model();
    let source = module(&model, "nested.demo");
    for (outer, member) in [
        ("Screen", "slots"),
        ("Screen", "slot0"),
        ("Rack", "rearSlots"),
    ] {
        let numbers: Vec<String> = nested_slot(&model, outer, member)
            .instances
            .iter()
            .map(|instance| instance.number.to_string())
            .collect();
        let entry = format!("{member}: {{ ord: ");
        let line = source
            .lines()
            .find(|line| line.trim_start().starts_with(&entry))
            .unwrap_or_else(|| panic!("no entry for {member}:\n{source}"));
        assert!(
            line.contains(&format!(
                "kind: \"nested\", instances: [{}], table: ",
                numbers.join(", ")
            )),
            "{line}"
        );
    }
    let slots: Vec<u32> = nested_slot(&model, "Screen", "slots")
        .instances
        .iter()
        .map(|instance| instance.number)
        .collect();
    assert_eq!(
        slots,
        [12, 11, 10, 14],
        "the fixture's lock is out of order"
    );
}

/// A nested entry names the table of the interface it nests, so `connect` needs
/// the outer table only. The table of a nested interface without a client class
/// (`Plate`) is named too.
///
/// Mutation: write the name of the outer interface, or write no `table`.
#[test]
fn a_nested_entry_names_the_table_of_its_nested_interface() {
    let source = module(&nested_model(), "nested.demo");
    for (member, table) in [
        ("slots", "Widget"),
        ("slot0", "Widget"),
        ("gauge", "Gauge"),
        ("plate", "Plate"),
        ("rearSlots", "Widget"),
    ] {
        let entry = format!("  {member}: {{ ord: ");
        let line = source
            .lines()
            .find(|line| line.starts_with(&entry))
            .unwrap_or_else(|| panic!("no entry for {member}:\n{source}"));
        assert!(line.ends_with(&format!(", table: {table} }},")), "{line}");
    }
}

/// A `const` table is not readable before its declaration, so the table of a
/// nested interface is declared before the table that names it, whatever the
/// order of the interfaces in the model.
///
/// Mutation: emit the interfaces in the order of the model.
#[test]
fn a_nested_interface_is_declared_before_the_interface_that_nests_it() {
    let position = |source: &str, name: &str| {
        source
            .find(&format!("\nexport const {name} = {{"))
            .unwrap_or_else(|| panic!("no table for {name}"))
    };
    let mut model = nested_model();
    // Move every nested interface after the interfaces that nest them, as a
    // source that declares the outer interface first.
    let late = ["Widget", "Gauge", "Plate"];
    model.interfaces.sort_by_key(|interface| {
        let name = match &interface.identity {
            Some(v1::interface::Identity::Declared(spelled)) => spelled.declared.as_str(),
            _ => "",
        };
        late.contains(&name)
    });
    let order: Vec<&str> = model
        .interfaces
        .iter()
        .filter_map(|interface| match &interface.identity {
            Some(v1::interface::Identity::Declared(spelled)) => Some(spelled.declared.as_str()),
            _ => None,
        })
        .collect();
    assert_eq!(
        order,
        ["Screen", "Rack", "Widget", "Gauge", "Plate"],
        "the test model declares the nested interfaces last"
    );
    let source = module(&model, "nested.demo");
    for (nested, outer) in [
        ("Widget", "Screen"),
        ("Widget", "Rack"),
        ("Gauge", "Screen"),
        ("Plate", "Screen"),
    ] {
        assert!(
            position(&source, nested) < position(&source, outer),
            "{nested} is declared after {outer}:\n{source}"
        );
    }
}

/// An internal and a public outer interface nest the same interface, which has
/// no client class because its only signal has an init override. `signalChecks`
/// reads the table of each of the three, and the module declares each capture
/// once, before `signalChecks`.
///
/// Mutation: make the `captured` set of `emit_signal_checks` not remove
/// duplicates.
#[test]
fn a_shared_nested_interface_without_a_class_has_one_table_capture() {
    let text = "package only\n\n/// A level.\ntype Level : integer [0..9]\n\n/// A widget.\ninterface Widget {\n  /// The level.\n  signal level : Level = 1 @10ms\n}\n\n/// An internal screen.\ninternal interface Screen {\n  /// The widget.\n  slot : Widget\n}\n\n/// A rack.\ninterface Rack {\n  /// The widget.\n  slot : Widget\n}\n";
    let output = ridlc::compile("only.ridl", text);
    assert!(
        output
            .diagnostics
            .iter()
            .all(|diagnostic| diagnostic.severity != ridl_core::diag::Severity::Error),
        "{:?}",
        output.diagnostics
    );
    let source = module(&codegen::lower(&output.package, &[]), "only");
    assert!(!source.contains("class WidgetClient"), "{source}");
    let checks = source
        .find("export function signalChecks")
        .unwrap_or_else(|| panic!("{source}"));
    for name in ["Screen", "Rack", "Widget"] {
        let capture = format!("const $table_{name} = {name};");
        assert_eq!(source.matches(&capture).count(), 1, "{capture}\n{source}");
        assert!(
            source.find(&capture).unwrap() < checks,
            "{capture}\n{source}"
        );
    }
}

#[test]
fn an_interface_with_nested_members_only_has_a_client() {
    let source = module(&nested_model(), "nested.demo");
    let rack = class_text(&source, "RackClient");
    assert!(
        rack.contains("  static readonly REAR_SLOTS = 2;\n"),
        "{rack}"
    );
    assert!(
        rack.contains("  rearSlots(index: number): WidgetClient | undefined {\n"),
        "{rack}"
    );
    assert!(!rack.contains("#ids"), "{rack}");
}

#[test]
fn a_fixed_only_nested_interface_has_no_accessor() {
    let source = module(&nested_model(), "nested.demo");
    let screen = class_text(&source, "ScreenClient");
    assert!(!screen.contains("plate("), "{screen}");
    assert!(
        screen.contains("// plate has no accessor: interface Plate has no client class"),
        "{screen}"
    );
    assert!(!source.contains("PlateClient"), "{source}");
    assert!(!source.contains("newPlateClientView"), "{source}");
}

#[test]
fn a_signal_only_nested_interface_adds_no_event_variant() {
    let source = module(&nested_model(), "nested.demo");
    let start = source.find("export type ScreenEvent =").expect("the union");
    let union = &source[start..start + source[start..].find("\n\n").expect("the union ends")];
    assert!(!union.contains("\"gauge\""), "{union}");
    assert!(
        union.contains("\"slots\"") && union.contains("\"slot0\""),
        "{union}"
    );
    let screen = class_text(&source, "ScreenClient");
    assert!(screen.contains("  gauge(): GaugeClient {\n"), "{screen}");
    assert!(
        !screen.contains("$view.onEvent") || !screen.contains("\"gauge\""),
        "{screen}"
    );
}

/// Mutation: register the checks of the first instance only.
#[test]
fn bind_registers_each_nested_signal_under_each_instance() {
    let source = module(&nested_model(), "nested.demo");
    let screen = class_text(&source, "ScreenClient");
    let bind = &screen[screen.find("static bind").expect("bind")..];
    let bind = &bind[..bind.find("\n  }\n").expect("end of bind")];
    for expected in [
        "const $type = codec.typeId($table_Widget.level.payload.type);",
        "for (const $number of [...$table_Screen.slots.instances, ...$table_Screen.slot0.instances]) {",
        "const $type = codec.typeId($table_Gauge.value.payload.type);",
        "for (const $number of $table_Screen.gauge.instances) {",
        "port.checkWith($number, entry.ord, entry.check);",
    ] {
        assert!(bind.contains(expected), "no `{expected}` in:\n{bind}");
    }
    assert_eq!(bind.matches("port.checkWith(").count(), 3, "{bind}");
    // A nested signal check is not registered under the outer number.
    assert_eq!(bind.matches("client.#iface").count(), 1, "{bind}");
    let checks = &source[source
        .find("export function signalChecks")
        .expect("signalChecks")..];
    assert!(
        checks.contains(
            "...[...$table_Screen.slots.instances, ...$table_Screen.slot0.instances].map(($number) => signalCheck(codec, { ...$table_Widget.level, iface: $number })),"
        ),
        "{checks}"
    );
}

/// A view is bound to the number of its instance: the constructor passes the
/// number that the table lists, not the interface's own number and not the
/// outer number.
///
/// Mutation: pass `$table_Widget.iface` or `$iface` to the factory.
#[test]
fn a_view_is_made_under_the_number_of_its_instance() {
    let source = module(&nested_model(), "nested.demo");
    let screen = class_text(&source, "ScreenClient");
    for line in [
        "this.#nested_slots = $table_Screen.slots.instances.map(($number) => newWidgetClientView(port, codec, $number));",
        "this.#nested_slot0 = newWidgetClientView(port, codec, $table_Screen.slot0.instances[0]);",
        "this.#nested_gauge = newGaugeClientView(port, codec, $table_Screen.gauge.instances[0]);",
    ] {
        assert!(screen.contains(line), "no `{line}` in:\n{screen}");
    }
    assert!(source.contains(
        "\nexport let newWidgetClientView: (port: $rt.StreamCaller & $rt.SignalReader & $rt.EventSource, codec: $rt.Codec, iface: number) => WidgetClient;\n"
    ));
    let widget = class_text(&source, "WidgetClient");
    assert!(
        widget.contains(
            "newWidgetClientView = (port, codec, iface) => new WidgetClient(port, codec, iface);"
        ),
        "{widget}"
    );
    // The factory is exported for the modules of other packages, and the
    // constructor of the class stays private.
    assert!(source.contains("@internal"), "{source}");
    assert!(widget.contains("private constructor("), "{widget}");
}

/// Renames the nested member `from` of the interface `name` to `to`.
fn rename_nested(model: &mut v1::Model, name: &str, from: &str, to: &str) {
    for slot in &mut interface(model, name).slots {
        if let Some(v1::interaction_slot::Occupant::Nested(nested)) = &mut slot.occupant
            && nested.name.as_ref().map(|n| n.declared.as_str()) == Some(from)
        {
            nested.name = Some(v1::Spellings {
                declared: to.to_string(),
                ..Default::default()
            });
            return;
        }
    }
    panic!("{name} nests {from}");
}

/// Two indexed members whose count constants spell the same name are refused.
///
/// Mutation: leave the count constants out of the collision check.
#[test]
fn two_count_constants_that_spell_one_name_are_refused() {
    let mut model = nested_model();
    rename_nested(&mut model, "Rack", "rearSlots", "slotA");
    let rack = interface(&mut model, "Rack");
    let mut second = rack.slots[0].clone();
    second.ordinal = 2;
    let Some(v1::interaction_slot::Occupant::Nested(nested)) = &mut second.occupant else {
        panic!("a nested slot");
    };
    nested.name = Some(v1::Spellings {
        declared: "slot_a".to_string(),
        ..Default::default()
    });
    rack.slots.push(second);
    let message = refusal(&model);
    assert_eq!(
        message,
        "`Rack.slot_a` in package `nested.demo` generates the constant `SLOT_A`, which collides with the constant `SLOT_A` that `Rack.slotA` generates in the client class `RackClient`"
    );
}

/// An accessor whose name equals a method that another member generates is
/// refused, as a member of any kind is.
///
/// Mutation: leave the nested accessors out of the method names that
/// `check_names` registers.
#[test]
fn a_nested_member_named_as_a_generated_method_is_refused() {
    let mut model = nested_model();
    rename_nested(&mut model, "Screen", "gauge", "subscribeBrightness");
    let message = refusal(&model);
    assert!(
        message.contains("`Screen.subscribeBrightness`")
            && message.contains("collides with the method `subscribeBrightness`"),
        "{message}"
    );
    for reserved in ["bind", "onEvent"] {
        let mut model = nested_model();
        rename_nested(&mut model, "Screen", "gauge", reserved);
        let message = refusal(&model);
        assert!(
            message.contains(&format!("`Screen.{reserved}`")),
            "{message}"
        );
    }
}

/// A declaration named as a view factory is refused.
#[test]
fn a_declaration_named_as_a_view_factory_is_refused() {
    let mut model = nested_model();
    interface(&mut model, "Rack").identity =
        Some(v1::interface::Identity::Declared(v1::Spellings {
            declared: "newWidgetClientView".to_string(),
            ..Default::default()
        }));
    let message = refusal(&model);
    assert!(message.contains("newWidgetClientView"), "{message}");
}

/// An outer interface whose only members are nested ones draws the event union
/// name through a nested member, so a declaration of that name is refused.
///
/// Mutation: leave `has_event_methods(nested.target)` out of `has_event`.
#[test]
fn the_event_union_of_a_nested_only_interface_reserves_its_name() {
    let mut model = nested_model();
    interface(&mut model, "Screen").identity =
        Some(v1::interface::Identity::Declared(v1::Spellings {
            declared: "RackEvent".to_string(),
            ..Default::default()
        }));
    let message = refusal(&model);
    assert!(message.contains("`RackEvent`"), "{message}");
    assert!(message.contains("collides with"), "{message}");
}

/// A nested signal that has a table entry but no client method still gets its
/// per-instance check in `signalChecks`, which reads the table through a
/// capture that no class declared.
///
/// Mutation: disable the capture block of `emit_signal_checks`.
#[test]
fn signal_checks_declare_the_capture_of_an_interface_without_a_class() {
    let mut model = nested_model();
    for slot in &mut interface(&mut model, "Gauge").slots {
        if let Some(v1::interaction_slot::Occupant::Interaction(interaction)) = &mut slot.occupant
            && let Some(v1::interaction::Shape::Signal(signal)) = &mut interaction.shape
        {
            signal.declared_init = Some("1".to_string());
        }
    }
    let source = module(&model, "nested.demo");
    assert!(!source.contains("GaugeClient"), "{source}");
    assert!(
        source.contains("\nconst $table_Gauge = Gauge;\n"),
        "{source}"
    );
    assert_eq!(source.matches("const $table_Gauge = Gauge;").count(), 1);
    assert!(
        source.contains(
            "...$table_Screen.gauge.instances.map(($number) => signalCheck(codec, { ...$table_Gauge.value, iface: $number })),"
        ),
        "{source}"
    );
    // The capture comes before `signalChecks`, which reads it.
    assert!(
        source.find("const $table_Gauge = Gauge;") < source.find("export function signalChecks"),
        "{source}"
    );
}

/// The source of a package `only` whose internal interface `Screen` nests a
/// `Widget`.
const INTERNAL_SCREEN_SOURCE: &str = "package only\n\n/// A level.\ntype Level : integer [0..9]\n\n/// An internal screen.\ninternal interface Screen {\n  /// The widget.\n  slot : Widget\n}\n\n/// A widget.\ninterface Widget {\n  /// Sets.\n  command set(level: Level) @[..50ms]\n  /// The level.\n  signal level : Level @10ms\n}\n";

/// The model of the single-file package `text`, which must compile with no
/// error.
fn text_model(text: &str) -> v1::Model {
    let output = ridlc::compile("text.ridl", text);
    assert!(
        output
            .diagnostics
            .iter()
            .all(|diagnostic| diagnostic.severity != ridl_core::diag::Severity::Error),
        "{:?}",
        output.diagnostics
    );
    codegen::lower(&output.package, &[])
}

/// An internal interface gets a table and no client class, so its nested
/// members get no accessor.
///
/// Mutations: read the table of a nested entry from `nested_members`, read the
/// order of emission from `nested_members`, or leave an internal outer
/// interface out of `signalChecks`.
#[test]
fn an_internal_outer_interface_gets_no_class_for_its_nested_members() {
    let source = module(&text_model(INTERNAL_SCREEN_SOURCE), "only");
    assert!(source.contains("export class WidgetClient"), "{source}");
    assert!(!source.contains("ScreenClient"), "{source}");
    assert!(
        source.contains("slot: { ord: 1, kind: \"nested\", instances: ["),
        "{source}"
    );
    // The table of the internal interface names the table it nests, and the
    // nested table is declared first.
    let entry = source
        .lines()
        .find(|line| line.starts_with("  slot: { ord: 1"))
        .unwrap_or_else(|| panic!("{source}"));
    assert!(entry.ends_with(", table: Widget },"), "{entry}");
    let widget = source
        .find("\nexport const Widget = {")
        .expect("Widget table");
    let screen = source
        .find("\nexport const Screen = {")
        .expect("Screen table");
    assert!(widget < screen, "{source}");
    // `signalChecks` covers the signal of the instance, which the internal
    // outer interface has no class to bind, and reads captured tables that
    // are each declared once.
    assert!(
        source.contains(
            "    ...$table_Screen.slot.instances.map(($number) => signalCheck(codec, { ...$table_Widget.level, iface: $number })),"
        ),
        "{source}"
    );
    for capture in [
        "const $table_Screen = Screen;",
        "const $table_Widget = Widget;",
    ] {
        assert_eq!(source.matches(capture).count(), 1, "{capture}\n{source}");
    }
    assert!(!source.contains("newWidgetClientView("), "{source}");
}

/// The source of a package whose nested interface `Widget` has two signals of
/// different payload types, and whose `Panel` nests it once and a `Valve` and
/// a `Bell` that hold commands and queries only, and events only.
const NESTED_KINDS_SOURCE: &str = "package kinds.demo\n\
type Level: integer [0..100]\n\
type Temp: integer [-40..85]\n\
interface Widget {\n\
  signal level: Level @10ms\n\
  signal temp: Temp @10ms\n\
}\n\
interface Valve {\n\
  command open(level: Level) @[..50ms]\n\
  query read(): Level @[..50ms]\n\
}\n\
interface Bell {\n\
  event rang: Level @[100ms..1s]\n\
}\n\
interface Panel {\n\
  widget: Widget\n\
  valve: Valve\n\
  bell: Bell\n\
}\n";

/// Every signal of a nested interface is registered under each instance, not
/// the first one only.
///
/// Mutation: take the first signal of the nested interface only in `bind` or
/// in `signalChecks` (`signals_of(first.target).into_iter().take(1)`).
#[test]
fn every_signal_of_a_nested_interface_is_checked_under_the_instance() {
    let source = module(&text_model(NESTED_KINDS_SOURCE), "kinds.demo");
    let panel = class_text(&source, "PanelClient");
    let bind = &panel[panel.find("static bind").expect("bind")..];
    let bind = &bind[..bind.find("\n  }\n").expect("end of bind")];
    for signal in ["level", "temp"] {
        let type_id = format!("codec.typeId($table_Widget.{signal}.payload.type);");
        assert!(bind.contains(&type_id), "no `{type_id}` in:\n{bind}");
    }
    assert_eq!(
        bind.matches("for (const $number of $table_Panel.widget.instances) {")
            .count(),
        2,
        "{bind}"
    );
    assert_eq!(
        bind.matches("port.checkWith($number, ").count(),
        2,
        "{bind}"
    );
    let checks = &source[source
        .find("export function signalChecks")
        .expect("signalChecks")..];
    for signal in ["level", "temp"] {
        let check = format!(
            "...$table_Panel.widget.instances.map(($number) => signalCheck(codec, {{ ...$table_Widget.{signal}, iface: $number }})),"
        );
        assert!(checks.contains(&check), "no `{check}` in:\n{checks}");
    }
}

/// A nested interface that has commands and queries only, and one that has
/// events only, get an accessor, and a call of the view goes out under the
/// number of the instance.
///
/// Mutation: leave the `call_members` or the `feed_members` condition out of
/// `has_own_items`.
#[test]
fn a_nested_interface_with_calls_only_or_events_only_has_an_accessor() {
    let source = module(&text_model(NESTED_KINDS_SOURCE), "kinds.demo");
    let panel = class_text(&source, "PanelClient");
    assert!(panel.contains("  valve(): ValveClient {\n"), "{panel}");
    assert!(panel.contains("  bell(): BellClient {\n"), "{panel}");
    assert!(
        panel.contains(
            "this.#nested_valve = newValveClientView(port, codec, $table_Panel.valve.instances[0]);"
        ),
        "{panel}"
    );
    let valve = class_text(&source, "ValveClient");
    assert!(
        valve.contains("this.#port.command(this.#iface, $table_Valve.open.ord, "),
        "{valve}"
    );
    assert!(
        valve.contains("this.#port.query(this.#iface, $table_Valve.read.ord, "),
        "{valve}"
    );
    let bell = class_text(&source, "BellClient");
    assert!(bell.contains("this.#port.listen(this.#iface, "), "{bell}");
    // The outer class has no event of its own: it adds no listener of its own
    // and delegates to the view, under the member name.
    assert!(
        source.contains(
            "export type PanelEvent =\n  | { readonly event: \"bell\"; readonly inner: BellEvent };\n"
        ),
        "{source}"
    );
    assert!(
        panel.contains(
            "this.#nested_bell.onEvent(($inner) => listener({ event: \"bell\", inner: $inner })),"
        ),
        "{panel}"
    );
    assert!(!panel.contains("this.#port.listen("), "{panel}");
}

/// The source of a package whose interface `Feed` has a stream member of its
/// own and nests a `Widget`, which has no stream member.
const NESTED_STREAM_SOURCE: &str = "package feed.demo\n\
type Level: integer [0..100]\n\
interface Widget {\n\
  command set(level: Level) @[..50ms]\n\
}\n\
interface Feed {\n\
  query chunks(): <bytes> @[..50ms]\n\
  widget: Widget\n\
}\n";

/// The port type of `bind` of an outer interface with a stream member of its
/// own includes `StreamCaller`, whether or not the interface nests.
///
/// Mutation: leave `self.streams` out of `PortFlags::union`.
#[test]
fn an_outer_interface_with_streams_of_its_own_binds_a_stream_caller() {
    let source = module(&text_model(NESTED_STREAM_SOURCE), "feed.demo");
    let feed = class_text(&source, "FeedClient");
    assert!(feed.contains("this.#port.queryStream("), "{feed}");
    let bind = &feed[feed.find("static bind").expect("bind")..];
    assert!(
        bind.starts_with("static bind<P extends $rt.StreamCaller"),
        "{bind}"
    );
    let widget = class_text(&source, "WidgetClient");
    assert!(!widget.contains("StreamCaller"), "{widget}");
}

/// A nested member named `iface` collides with the metadata key of the
/// interface table.
///
/// Mutation: leave the `Occupant::Nested` arm out of the table-metadata check
/// of `check_names`.
#[test]
fn a_nested_member_named_iface_is_refused() {
    let mut model = nested_model();
    rename_nested(&mut model, "Screen", "gauge", "iface");
    let message = refusal(&model);
    assert!(message.contains("Screen.iface"), "{message}");
    assert!(
        message.contains("interface-table metadata key `iface`"),
        "{message}"
    );
}

/// `bind` registers a nested signal only when the nested interface has a
/// client method for it, while `signalChecks` covers every signal that has a
/// table entry.
///
/// Mutation: select every signal slot of the nested interface for `bind`.
#[test]
fn bind_skips_a_nested_signal_without_a_client_method() {
    let mut model = text_model(NESTED_KINDS_SOURCE);
    // A signal with a declared initial value has a table entry and no client
    // method.
    for slot in &mut interface(&mut model, "Widget").slots {
        if let Some(v1::interaction_slot::Occupant::Interaction(interaction)) = &mut slot.occupant
            && interaction.name.as_ref().map(|n| n.declared.as_str()) == Some("temp")
            && let Some(v1::interaction::Shape::Signal(signal)) = &mut interaction.shape
        {
            signal.declared_init = Some("1".to_string());
        }
    }
    let source = module(&model, "kinds.demo");
    let panel = class_text(&source, "PanelClient");
    let bind = &panel[panel.find("static bind").expect("bind")..];
    let bind = &bind[..bind.find("\n  }\n").expect("end of bind")];
    assert!(
        bind.contains("codec.typeId($table_Widget.level.payload.type);"),
        "{bind}"
    );
    assert!(!bind.contains("$table_Widget.temp"), "{bind}");
    let checks = &source[source
        .find("export function signalChecks")
        .expect("signalChecks")..];
    assert!(
        checks.contains("signalCheck(codec, { ...$table_Widget.temp, iface: $number })"),
        "{checks}"
    );
}

/// The source of `svc.demo`: the service `Rack` with an inline body of a
/// signal, an event, a command, a query, a stream, an upload and a nested
/// member of the package's own `Widget`.
const INLINE_SOURCE: &str = "package svc.demo\n\
type Level: integer [0..100]\n\
interface Widget {\n\
  signal level: Level @10ms\n\
  command set(level: Level) @[..50ms]\n\
}\n\
service Rack {\n\
  signal level: Level @10ms\n\
  event tripped: Level @[100ms..1s]\n\
  command ping(level: Level) @[..50ms]\n\
  query echo(level: Level): Level @[..200ms]\n\
  query tail(): <string> @[..200ms]\n\
  command put(data: <bytes>) @[..200ms]\n\
  widget: Widget\n\
}\n";

/// An inline service body gets the member table, the client class, the signal
/// checks and the event union that a named interface gets, under the service's
/// declared name. It gets no view factory, because it cannot be nested.
///
/// Mutations: read only `Identity::Declared` at any of the sites that walk the
/// shapes of the model, or name the shape by the service's global name.
#[test]
fn an_inline_service_body_gets_a_table_and_a_client_class() {
    let source = module(&text_model(INLINE_SOURCE), "svc.demo");
    for expected in [
        "/** The members of service `Rack`, interface number `",
        "export const Rack = {",
        "export type RackEvent =",
        "export class RackClient {",
        "/** The client of service `Rack`. */",
        "const streamEntry = Rack.tail;",
        "this.#port.queryStream(",
        "this.#port.commandStream(",
        "signalCheck(codec, $table_Rack.level),",
    ] {
        assert!(source.contains(expected), "{expected}\n{source}");
    }
    let class = class_text(&source, "RackClient");
    for method in [
        "async ping(",
        "async echo(",
        "tail(",
        "put(",
        "subscribeLevel(",
        "subscribeTripped(",
        "onEvent(",
    ] {
        assert!(class.contains(method), "{method}\n{class}");
    }
    assert!(!source.contains("newRackClientView"), "{source}");
}

/// The `/** */` comment directly above `export class <name>` in `source`.
fn class_doc<'a>(source: &'a str, name: &str) -> &'a str {
    let class = source
        .find(&format!("export class {name} {{"))
        .unwrap_or_else(|| panic!("no class {name} in:\n{source}"));
    let head = &source[..class];
    let start = head.rfind("/**").expect("a comment before the class");
    &head[start..]
}

/// The client class of an inline service body carries the service's doc: the
/// text, its links, `@see`, `@since` and `@deprecated`, as the class of a named
/// interface carries the interface's. The model keeps them on the service and
/// leaves the doc fields of the shape empty.
///
/// Mutation: read the doc fields of the shape.
#[test]
fn the_client_class_of_an_inline_service_body_carries_the_service_doc() {
    let doc = "/// The climate of the cabin, as a [Level].\n\
/// @see Level\n\
/// @since 1.2\n\
/// @deprecated use Other\n";
    let body = "{\n  signal level: Level @10ms\n}\n";
    let source = module(
        &text_model(&format!(
            "package svc.demo\ntype Level: integer [0..100]\n\
{doc}interface Cabin {body}{doc}service Climate {body}"
        )),
        "svc.demo",
    );
    let named = class_doc(&source, "CabinClient");
    for expected in [
        "The climate of the cabin, as a {@link t.Level}.",
        "@see {@link t.Level}",
        "@since 1.2",
        "@deprecated use Other",
    ] {
        assert!(named.contains(expected), "{expected}\n{named}");
    }
    assert_eq!(class_doc(&source, "ClimateClient"), named);
}

/// Each inline service body of a package gets its own table and class, under
/// its own declared name and with its own doc.
///
/// Mutation: resolve every inline shape to the first service of the model.
#[test]
fn two_inline_service_bodies_of_one_package_keep_their_own_names() {
    let source = module(
        &text_model(
            "package svc.demo\n\
type Level: integer [0..100]\n\
/// The rack.\n\
service Rack {\n\
  signal level: Level @10ms\n\
}\n\
/// The tank.\n\
service Tank {\n\
  signal depth: Level @10ms\n\
}\n",
        ),
        "svc.demo",
    );
    let rack = class_text(&source, "RackClient");
    let tank = class_text(&source, "TankClient");
    assert!(rack.contains("subscribeLevel("), "{rack}");
    assert!(!rack.contains("subscribeDepth("), "{rack}");
    assert!(tank.contains("subscribeDepth("), "{tank}");
    assert!(source.contains("export const Rack = {"), "{source}");
    assert!(source.contains("export const Tank = {"), "{source}");
    assert!(class_doc(&source, "RackClient").contains("The rack."));
    assert!(class_doc(&source, "TankClient").contains("The tank."));
}

/// A package whose only signals are in an inline service body gets
/// `signalChecks`.
///
/// Mutation: leave the inline bodies out of `has_signals` (the collision check
/// no longer reserves the helper names), or out of the loops that write the
/// checks.
#[test]
fn a_package_whose_only_signals_are_in_an_inline_body_reserves_the_check_helpers() {
    let text = "package svc.demo\n\
type Level: integer [0..100]\n\
service Rack {\n\
  signal level: Level @10ms\n\
}\n";
    let source = module(&text_model(text), "svc.demo");
    assert!(source.contains("export function signalChecks("), "{source}");
    assert!(
        source.contains("signalCheck(codec, $table_Rack.level),"),
        "{source}"
    );
    // An induced tuple named `signalCheck` cannot come from a source, so the
    // model is renamed.
    let mut model = text_model(&format!(
        "{text}interface Valve {{\n  query read(a: Level, b: Level): Level @[..50ms]\n}}\n"
    ));
    let tuple = model.tuples.first_mut().expect("the parameter tuple");
    tuple.name.as_mut().expect("its name").rust = "signalCheck".to_string();
    let message = refusal(&model);
    assert!(
        message.contains("collides with `runtime signal helper signalCheck`"),
        "{message}"
    );
}

/// The table, the client class and the event union of an inline service body
/// collide with another export of the module as those of a named interface do.
/// Each pair below is accepted by the compiler, and the named interface is
/// emitted first, so the refusal comes from the inline body's registration.
///
/// Mutations: leave out, for an inline body, the registration of the table
/// name, of the client class name, or of the event union name.
#[test]
fn the_exports_of_an_inline_service_body_collide_as_those_of_an_interface() {
    let source = |interface: &str, service: &str, member: &str| {
        format!(
            "package svc.demo\n\
type Level: integer [0..100]\n\
interface {interface} {{\n  signal other: Level @10ms\n}}\n\
service {service} {{\n  {member}\n}}\n"
        )
    };
    let signal = "signal level: Level @10ms";
    let event = "event tripped: Level @[100ms..1s]";
    for (text, label) in [
        (source("Cab", "CabClient", signal), "CabClient"),
        (source("CabClient", "Cab", signal), "Cab client class"),
        (source("CabEvent", "Cab", event), "Cab event union"),
    ] {
        let message = refusal(&text_model(&text));
        assert!(
            message.contains(&format!("`{label}` in package `svc.demo` collides with")),
            "{label}: {message}"
        );
    }
}

/// The `$table_` capture of an inline service body collides with the capture of
/// a nested interface of another package. A source cannot spell the pair, since
/// a service name starts with an upper-case letter and the capture of another
/// package starts with its package name, so the model is renamed.
///
/// Mutation: leave the capture of an inline body out of `check_names`.
#[test]
fn the_table_capture_of_an_inline_service_body_is_reserved() {
    let outer = "package other.demo\n\
import other.parts.Widget\n\
type Gain: integer [0..10]\n\
service Gauge {\n\
  command tune(gain: Gain) @[..50ms]\n\
}\n\
interface Screen {\n\
  widget : Widget\n\
}\n";
    let mut pair = pair(outer, OTHER_PARTS);
    let spellings = pair.outer_model.services[0]
        .declared
        .as_mut()
        .expect("the spellings");
    spellings.declared = "other_parts_Widget".to_string();
    let message = match pair.generate_outer() {
        Err(GenerateError::Unrepresentable(message)) => message,
        other => panic!("the capture must be refused, got {other:?}"),
    };
    assert!(message.contains("$table_other_parts_Widget"), "{message}");
}

/// A nested member of an inline service body gets the entry, the accessor, the
/// view and the signal checks that one of a named interface gets.
///
/// Mutation: leave the inline body out of `discover_nested`.
#[test]
fn a_nested_member_of_an_inline_service_body_is_generated() {
    let source = module(&text_model(INLINE_SOURCE), "svc.demo");
    assert!(source.contains("table: Widget },"), "{source}");
    let widget = source.find("export const Widget = {").expect("Widget");
    let rack = source.find("export const Rack = {").expect("Rack");
    assert!(widget < rack, "{source}");
    let class = class_text(&source, "RackClient");
    assert!(class.contains("widget(): WidgetClient {"), "{class}");
    assert!(
        class.contains("newWidgetClientView(port, codec, $table_Rack.widget.instances[0]);"),
        "{class}"
    );
    assert!(
        source.contains("...$table_Rack.widget.instances.map(($number) => signalCheck(codec, { ...$table_Widget.level, iface: $number })),"),
        "{source}"
    );
}

/// A member of an inline service body that takes a method name of the client
/// class is refused, as for a named interface.
///
/// Mutation: leave the inline body out of the client class part of
/// `check_names`.
#[test]
fn a_member_of_an_inline_service_body_named_as_a_method_of_the_class_is_refused() {
    let model = text_model(
        "package svc.demo\n\
type Level: integer [0..100]\n\
service Climate {\n\
  signal bind: Level @10ms\n\
}\n",
    );
    let message = refusal(&model);
    assert!(
        message.contains("`Climate.bind` in package `svc.demo` collides with the static method `bind` of the client class `ClimateClient`"),
        "{message}"
    );
}

/// A model whose inline service shape has no `declared` spelling is refused.
///
/// Mutation: skip the shape, or name it by the service's global name.
#[test]
fn an_inline_service_body_without_a_declared_spelling_is_refused() {
    let mut absent = text_model(INLINE_SOURCE);
    absent.services[0].declared = None;
    let mut empty = text_model(INLINE_SOURCE);
    empty.services[0]
        .declared
        .as_mut()
        .expect("the spellings")
        .declared
        .clear();
    for model in [absent, empty] {
        let message = refusal(&model);
        assert!(
            message.contains("an interface shape has no `declared` spelling"),
            "{message}"
        );
    }
}

/// Two packages of one unit, `other.demo` and `other.parts`, compiled
/// together, with the codegen model of each lowered over the other. A nested
/// member names an interface of its own unit only, so the two packages are
/// the directories `demo` and `parts` of the unit `other`.
struct Pair {
    outer: v2::Package,
    other: v2::Package,
    outer_model: v1::Model,
    other_model: v1::Model,
}

/// Compiles the packages `other.<dir>` of one unit named `other`, one per
/// `(dir, source)` pair, and returns them in that order.
fn compile_unit(sources: &[(&str, &str)]) -> Vec<v2::Package> {
    let root = tempfile::tempdir().expect("a temp dir");
    std::fs::write(
        root.path().join("ridl.toml"),
        "[package]\nname = \"other\"\nversion = \"1.0.0\"\n\n[backend.rust]\nencodings = \
         [\"flatbuffers\"]\n\n[backend.typescript]\ncodec = true\n\n[lints]\nmissing-docs = \
         \"allow\"\n",
    )
    .expect("write the manifest");
    for (dir, source) in sources {
        let member = root.path().join(dir);
        std::fs::create_dir(&member).expect("create a package directory");
        std::fs::write(member.join("src.ridl"), source).expect("write a source");
    }
    let mut db = ridl_core::RidlDatabase::default();
    let output = ridlc::compile_workspace(&mut db, root.path()).expect("load the unit");
    assert!(
        output
            .diagnostics
            .iter()
            .all(|diagnostic| diagnostic.severity != ridl_core::diag::Severity::Error),
        "the unit must compile with no error, got: {:?}",
        output.diagnostics,
    );
    sources
        .iter()
        .map(|(dir, _)| {
            let name = format!("other.{dir}");
            output
                .checked
                .iter()
                .find(|checked| checked.ir.name == name)
                .unwrap_or_else(|| panic!("the unit declares {name}"))
                .ir
                .clone()
        })
        .collect()
}

/// Compiles the package `other.demo`, whose source is `outer`, and the
/// package `other.parts`, whose source is `other`, as one unit.
fn pair(outer: &str, other: &str) -> Pair {
    let mut packages = compile_unit(&[("demo", outer), ("parts", other)]).into_iter();
    let (outer, other) = (packages.next().unwrap(), packages.next().unwrap());
    Pair {
        outer_model: codegen::lower(&outer, &[&other]),
        other_model: codegen::lower(&other, &[&outer]),
        outer,
        other,
    }
}

impl Pair {
    fn generate_outer(&self) -> Result<Option<ridl_backend_ts::GeneratedTs>, GenerateError> {
        generate_codec_with(
            &self.outer_model,
            &self.outer,
            &[OtherPackage {
                model: &self.other_model,
                package: &self.other,
            }],
            "other.demo",
        )
    }

    /// The codec module of `other.demo`.
    fn outer_module(&self) -> String {
        self.generate_outer()
            .expect("the outer module generates")
            .expect("the outer package has a codec module")
            .source
    }

    /// The codec module of `other.parts`.
    fn other_module(&self) -> String {
        generate_codec_with(&self.other_model, &self.other, &[], "other.parts")
            .expect("the other module generates")
            .expect("the other package has a codec module")
            .source
    }
}

/// The package `other.parts`: a `Widget` with a signal, an event, a command and
/// a query.
const OTHER_PARTS: &str = "package other.parts\n\
type Level: integer [0..100]\n\
interface Widget {\n\
  signal level: Level @10ms\n\
  event moved: Level @[100ms..1s]\n\
  command setLevel(level: Level) @[..50ms]\n\
  query read(at: Level): Level @[..200ms]\n\
}\n";

/// A `Screen` of `nested.demo` that nests the `Widget` of `other.parts` as an
/// indexed and as a named member.
const SCREEN_OF_OTHER: &str = "package other.demo\n\
import other.parts.Widget\n\
interface Screen {\n\
  slots : [Widget; 2]\n\
  slot0 : Widget\n\
}\n";

#[test]
fn a_nested_interface_of_another_package_is_generated() {
    let source = pair(SCREEN_OF_OTHER, OTHER_PARTS).outer_module();
    insta::assert_snapshot!("nested_foreign", &source);
    for expected in [
        "import * as other_parts_codec from \"./other.parts.codec.js\"",
        "table: other_parts_codec.Widget",
        "other_parts_codec.newWidgetClientView(",
        "slots(index: number): other_parts_codec.WidgetClient | undefined",
        "inner: other_parts_codec.WidgetEvent",
    ] {
        assert!(source.contains(expected), "no `{expected}` in:\n{source}");
    }
}

#[test]
fn each_view_factory_is_exported() {
    let source = pair(SCREEN_OF_OTHER, OTHER_PARTS).other_module();
    assert!(
        source.contains("export let newWidgetClientView"),
        "{source}"
    );
    assert!(source.contains("@internal"), "{source}");
    assert!(
        !source.contains("the module does not export it"),
        "{source}"
    );
}

/// The direct caller that has no model of another package still refuses.
#[test]
fn generate_codec_refuses_a_nested_interface_of_another_package() {
    let pair = pair(SCREEN_OF_OTHER, OTHER_PARTS);
    let message = refusal(&pair.outer_model);
    assert!(
        message.contains("`Screen.slots` in package `other.demo` nests")
            && message.contains("which package `other.parts` declares")
            && message.contains("generate_codec_with"),
        "{message}"
    );
}

/// The two interfaces are told apart by their package: each accessor has the
/// class of its own interface, and each signal is checked under the instances
/// of the member that nests it.
#[test]
fn two_nested_interfaces_with_one_name_stay_apart() {
    let outer = "package other.demo\n\
import other.parts.Widget\n\
type Gain: integer [0..10]\n\
interface Widget {\n\
  signal gain: Gain @10ms\n\
}\n\
interface Screen {\n\
  near : Widget\n\
  far : other.parts.Widget\n\
}\n";
    let source = pair(outer, OTHER_PARTS).outer_module();
    insta::assert_snapshot!("nested_same_name", &source);
    let screen = class_text(&source, "ScreenClient");
    assert!(screen.contains("  near(): WidgetClient {"), "{screen}");
    assert!(
        screen.contains("  far(): other_parts_codec.WidgetClient {"),
        "{screen}"
    );
    assert!(
        screen.contains(
            "this.#nested_near = newWidgetClientView(port, codec, $table_Screen.near.instances[0]);"
        ),
        "{screen}"
    );
    assert!(
        screen.contains("this.#nested_far = other_parts_codec.newWidgetClientView(port, codec, $table_Screen.far.instances[0]);"),
        "{screen}"
    );
    let checks = &source[source
        .find("export function signalChecks")
        .expect("signalChecks")..];
    assert!(
        checks.contains(
            "...$table_Screen.near.instances.map(($number) => signalCheck(codec, { ...$table_Widget.gain, iface: $number })),"
        ),
        "{checks}"
    );
    assert!(
        checks.contains(
            "...$table_Screen.far.instances.map(($number) => signalCheck(codec, { ...$table_other_parts_Widget.level, iface: $number })),"
        ),
        "{checks}"
    );
    assert!(
        !checks.contains("$table_Widget.level")
            && !checks.contains("$table_other_parts_Widget.gain"),
        "{checks}"
    );
}

/// The interface numbers of two packages are not unique across them, so the
/// facts of one package are not read for an interface of the other.
///
/// `Screen` has members of its own at the same ordinals as `Widget`, and takes
/// the number of `Plate`, which has a fixed member only and so has no client
/// class. Reading the members of `Plate` from the maps of `Screen` would give
/// `Plate` an accessor and the events of `Screen` to the nested view.
///
/// Mutation: read the members of the nested interface from the maps of the
/// package that nests it (`self.has_own_items(nested.target)` in
/// `accessors`).
#[test]
fn equal_interface_numbers_of_two_packages_do_not_mix() {
    let other = format!("{OTHER_PARTS}interface Plate {{\n  fixed id: Level\n}}\n");
    let outer = "package other.demo\n\
import other.parts.Widget\n\
import other.parts.Plate\n\
type Gain: integer [0..10]\n\
interface Screen {\n\
  command tune(gain: Gain) @[..50ms]\n\
  query peek(): Gain @[..50ms]\n\
  signal brightness: Gain @10ms\n\
  event dimmed: Gain @[100ms..1s]\n\
  far : Widget\n\
  plate : Plate\n\
}\n";
    let mut pair = pair(outer, &other);
    let number_of = |model: &v1::Model, name: &str| {
        model
            .interfaces
            .iter()
            .find(|interface| matches!(&interface.identity, Some(v1::interface::Identity::Declared(n)) if n.declared == name))
            .unwrap_or_else(|| panic!("no interface {name}"))
            .number
    };
    let plate = number_of(&pair.other_model, "Plate");
    for interface in &mut pair.outer_model.interfaces {
        if matches!(&interface.identity, Some(v1::interface::Identity::Declared(n)) if n.declared == "Screen")
        {
            interface.number = plate;
        }
    }
    let source = pair.outer_module();
    let screen = class_text(&source, "ScreenClient");
    // The outer interface has the members of the outer interface only, and
    // the nested view is the class of the other package.
    for own in ["tune(", "peek(", "brightness(", "subscribeDimmed("] {
        assert!(screen.contains(own), "no `{own}` in:\n{screen}");
    }
    for foreign in [
        "setLevel(",
        "read(",
        "subscribeMoved(",
        "subscribeLevel(",
        "readLevel(",
    ] {
        assert!(
            !screen.contains(&format!("  {foreign}"))
                && !screen.contains(&format!("async {foreign}")),
            "`{foreign}` in:\n{screen}"
        );
    }
    assert!(
        screen.contains("far(): other_parts_codec.WidgetClient {"),
        "{screen}"
    );
    assert!(!screen.contains("plate()"), "{screen}");
    assert!(!screen.contains("#nested_plate"), "{screen}");
    assert!(
        source.contains("inner: other_parts_codec.WidgetEvent"),
        "{source}"
    );
    assert!(!source.contains("other_parts_codec.PlateEvent"), "{source}");
}

#[test]
fn a_foreign_nested_interface_of_fixed_members_has_no_accessor() {
    let other = "package other.parts\n\
type Level: integer [0..100]\n\
interface Plate {\n\
  fixed id: Level\n\
}\n";
    let outer = "package other.demo\n\
import other.parts.Plate\n\
interface Screen {\n\
  plate : Plate\n\
}\n";
    let source = pair(outer, other).outer_module();
    assert!(
        source.contains("plate: { ord: 1, kind: \"nested\", instances: ["),
        "{source}"
    );
    assert!(
        source.contains("table: other_parts_codec.Plate }"),
        "{source}"
    );
    assert!(!source.contains("plate()"), "{source}");
    assert!(!source.contains("ScreenClient"), "{source}");
    assert!(!source.contains("$table_other_parts_Plate"), "{source}");
}

/// A package with no payload type and no stream call gets no codec module, so
/// a nested interface of it cannot be imported.
#[test]
fn a_nested_interface_in_a_package_without_a_codec_module_is_refused() {
    let other = "package other.parts\n\
interface Marker {\n\
}\n";
    let outer = "package other.demo\n\
import other.parts.Marker\n\
interface Screen {\n\
  marker : Marker\n\
}\n";
    let pair = pair(outer, other);
    assert!(
        !has_codec_module(&pair.other_model, &pair.other).expect("decides"),
        "the other package has a codec module"
    );
    let message = match pair.generate_outer() {
        Err(GenerateError::Unrepresentable(message)) => message,
        other => panic!("the member must be refused, got {other:?}"),
    };
    assert!(
        message.contains("`Screen.marker`")
            && message.contains("other.parts")
            && message.contains("gets no codec module"),
        "{message}"
    );
}

/// The files that the TypeScript backend writes for `package` with the option
/// `codec`, built over the packages `others` of the build as `ridl build`
/// does: the request holds no model, so the backend lowers the raw IR.
fn backend_files(package: &v2::Package, others: &[&v2::Package]) -> Vec<(String, String)> {
    use ridl_ir::codegen::Backend as _;

    let request = v1::CodegenRequest {
        model: None,
        artifact_base: package.name.clone(),
        options: vec![v1::BackendOption {
            key: "codec".to_string(),
            value: "true".to_string(),
        }],
        ..Default::default()
    };
    let backend = ridl_backend_ts::Backend::new(codegen::RawIr { package, others });
    let response = backend.generate(&request);
    assert!(
        response.diagnostics.is_empty(),
        "{:?}",
        response.diagnostics
    );
    response
        .files
        .into_iter()
        .filter_map(|file| match file.content {
            Some(v1::generated_file::Content::Text(text)) => Some((file.path, text)),
            _ => None,
        })
        .collect()
}

/// The backend gives the codec of a package that another one nests the models
/// of every package it needs, not only the packages that the first one nests.
///
/// `other.demo` nests `Widget` of `other.parts` only. `Widget` has a signal
/// whose payload type `Level` is declared in `other.extra`, and `Rack`, a
/// second interface of `other.parts`, nests `Lamp` of `other.extra`.
///
/// Mutations: drop `wanted.extend(nested_packages(&model))` in
/// `lowered_nested_packages` (the models given hold no `other.extra`), or
/// leave the packages other than the lowered one out of the scope of the
/// lowering of a package that is nested (the lowering of `other.parts` finds
/// no package that declares `Level`).
#[test]
fn a_package_that_is_nested_is_lowered_over_every_other_package_of_the_build() {
    let demo = "package other.demo\n\
import other.parts.Widget\n\
interface Screen {\n\
  widget : Widget\n\
}\n";
    let parts = "package other.parts\n\
import other.extra.Level\n\
import other.extra.Lamp\n\
interface Widget {\n\
  signal level: Level @10ms\n\
}\n\
interface Rack {\n\
  lamp : Lamp\n\
}\n";
    let extra = "package other.extra\n\
type Level: integer [0..100]\n\
interface Lamp {\n\
  signal on: Level @10ms\n\
}\n";
    let mut packages =
        compile_unit(&[("demo", demo), ("parts", parts), ("extra", extra)]).into_iter();
    let (demo, parts, extra) = (
        packages.next().unwrap(),
        packages.next().unwrap(),
        packages.next().unwrap(),
    );
    let files = backend_files(&demo, &[&parts, &extra]);
    let names: Vec<&str> = files.iter().map(|(path, _)| path.as_str()).collect();
    assert_eq!(names, ["other.demo.ts", "other.demo.codec.ts"]);
    let source = &files[1].1;
    assert!(
        source
            .contains("signalCheck(codec, { ...$table_other_parts_Widget.level, iface: $number })"),
        "{source}"
    );
}

/// The number of the interface `name` of `model`.
fn interface_number(model: &v1::Model, name: &str) -> u32 {
    model
        .interfaces
        .iter()
        .find(|interface| matches!(&interface.identity, Some(v1::interface::Identity::Declared(n)) if n.declared == name))
        .unwrap_or_else(|| panic!("no interface {name}"))
        .number
}

/// Gives the interface `name` of `model` the number `number`, and the
/// interface that held it the number `name` held.
fn swap_interface_number(model: &mut v1::Model, name: &str, number: u32) {
    let old = interface_number(model, name);
    for interface in &mut model.interfaces {
        if interface.number == number {
            interface.number = old;
        }
    }
    interface(model, name).number = number;
}

/// An own and a foreign nested interface that have one interface number are
/// two groups of signal checks: the numbers of two packages are not unique
/// across them, so a group is told apart by its package as well.
///
/// Mutation: drop `left.foreign == right.foreign` from `same` in
/// `nested_signal_groups` (the check of the foreign signal is lost).
#[test]
fn nested_interfaces_of_two_packages_with_one_number_are_two_groups() {
    let outer = "package other.demo\n\
import other.parts.Widget\n\
type Gain: integer [0..10]\n\
interface Widget {\n\
  signal gain: Gain @10ms\n\
}\n\
interface Screen {\n\
  near : Widget\n\
  far : other.parts.Widget\n\
}\n";
    let mut pair = pair(outer, OTHER_PARTS);
    let foreign = interface_number(&pair.other_model, "Widget");
    swap_interface_number(&mut pair.outer_model, "Widget", foreign);
    let source = pair.outer_module();
    let checks = &source[source
        .find("export function signalChecks")
        .expect("signalChecks")..];
    assert!(
        checks.contains(
            "...$table_Screen.near.instances.map(($number) => signalCheck(codec, { ...$table_Widget.gain, iface: $number })),"
        ),
        "{checks}"
    );
    assert!(
        checks.contains(
            "...$table_Screen.far.instances.map(($number) => signalCheck(codec, { ...$table_other_parts_Widget.level, iface: $number })),"
        ),
        "{checks}"
    );
}

/// An `internal` interface that nests an interface of another package still
/// has its signals checked under the instances: the module writes
/// `signalChecks` for them, though no client class names the outer interface.
///
/// Mutation: drop `.chain(self.internal_nested_members.values())` in
/// `has_foreign_nested_signals` (the module writes no `signalChecks`).
#[test]
fn an_internal_interface_with_a_foreign_nested_member_is_checked() {
    let outer = "package other.demo\n\
import other.parts.Widget\n\
internal interface Screen {\n\
  widget : Widget\n\
}\n";
    let source = pair(outer, OTHER_PARTS).outer_module();
    assert!(source.contains("export function signalChecks"), "{source}");
    assert!(
        source.contains(
            "...$table_Screen.widget.instances.map(($number) => signalCheck(codec, { ...$table_other_parts_Widget.level, iface: $number })),"
        ),
        "{source}"
    );
    assert!(!source.contains("ScreenClient"), "{source}");
}

/// One module nests the interfaces of two other packages: it imports the
/// codec module of each and checks the signals of each.
///
/// Mutation: take only the first package of `foreign_nested_packages()` in
/// `codec_import_packages` (one import and one check are missing).
#[test]
fn a_module_that_nests_interfaces_of_two_packages_imports_both() {
    let demo = "package other.demo\n\
import other.parts.Widget\n\
import other.extra.Lamp\n\
interface Screen {\n\
  widget : Widget\n\
  lamp : Lamp\n\
}\n";
    let extra = "package other.extra\n\
type Brightness: integer [0..9]\n\
interface Lamp {\n\
  signal on: Brightness @10ms\n\
  command dim(level: Brightness) @[..50ms]\n\
}\n";
    let mut packages =
        compile_unit(&[("demo", demo), ("parts", OTHER_PARTS), ("extra", extra)]).into_iter();
    let (demo, parts, extra) = (
        packages.next().unwrap(),
        packages.next().unwrap(),
        packages.next().unwrap(),
    );
    let files = backend_files(&demo, &[&parts, &extra]);
    let source = &files[1].1;
    for expected in [
        "import * as other_parts_codec from \"./other.parts.codec.js\"",
        "import * as other_extra_codec from \"./other.extra.codec.js\"",
        "other_parts_codec.newWidgetClientView(",
        "other_extra_codec.newLampClientView(",
        "signalCheck(codec, { ...$table_other_parts_Widget.level, iface: $number })",
        "signalCheck(codec, { ...$table_other_extra_Lamp.on, iface: $number })",
    ] {
        assert!(source.contains(expected), "no `{expected}` in:\n{source}");
    }
}

/// The capture of the member table of a nested interface of another package
/// is a module-level name, so an interface of this package that spells it is
/// refused. A model can have this collision: the package `other.parts` and an
/// interface `Widget` give `$table_other_parts_Widget`, and so does an
/// interface named `other_parts_Widget`.
///
/// Mutation: skip the registration of the capture (wrap the loop over
/// `captures` in `if false`).
#[test]
fn an_interface_named_as_the_table_capture_of_a_foreign_interface_is_refused() {
    let outer = "package other.demo\n\
import other.parts.Widget\n\
type Gain: integer [0..10]\n\
interface Gauge {\n\
  signal gain: Gain @10ms\n\
}\n\
interface Screen {\n\
  widget : Widget\n\
}\n";
    let mut pair = pair(outer, OTHER_PARTS);
    interface(&mut pair.outer_model, "Gauge").identity =
        Some(v1::interface::Identity::Declared(v1::Spellings {
            declared: "other_parts_Widget".to_string(),
            ..Default::default()
        }));
    let message = match pair.generate_outer() {
        Err(GenerateError::Unrepresentable(message)) => message,
        other => panic!("the model must be refused, got {other:?}"),
    };
    assert!(
        message.contains("`$table_other_parts_Widget`")
            && message.contains("table capture of the nested interface Widget"),
        "{message}"
    );
}

/// The event union of an interface is named when a nested member of another
/// package has an event, though the interface has none of its own events.
///
/// Mutation: read the events of the nested interface from this package
/// (`self` in place of `self.home(nested)` in the registration of the event
/// union name, in `check_names`).
#[test]
fn an_interface_named_as_the_event_union_of_a_foreign_nested_event_is_refused() {
    let outer = "package other.demo\n\
import other.parts.Widget\n\
type Gain: integer [0..10]\n\
interface Gauge {\n\
  signal gain: Gain @10ms\n\
}\n\
interface Screen {\n\
  widget : Widget\n\
}\n";
    let mut pair = pair(outer, OTHER_PARTS);
    interface(&mut pair.outer_model, "Gauge").identity =
        Some(v1::interface::Identity::Declared(v1::Spellings {
            declared: "ScreenEvent".to_string(),
            ..Default::default()
        }));
    let message = match pair.generate_outer() {
        Err(GenerateError::Unrepresentable(message)) => message,
        other => panic!("the model must be refused, got {other:?}"),
    };
    assert!(
        message.contains("`ScreenEvent`") && message.contains("Screen event union"),
        "{message}"
    );
}

/// The signal of a nested interface of another package gets a method in the
/// view only when its payload type has an `init<Name>` function in the module
/// of that package. A union whose first arm is declared in a third package has
/// the init flag set in the model and no such function, so the signal gets no
/// method, and the interface gets no accessor and no view.
///
/// Mutation: build the codec of the other package with `None` in place of
/// `Some(&inits)` in `foreign_target` (the module nests a view of a class the
/// other package does not write, with an accessor `widget()`).
#[test]
fn a_foreign_signal_whose_payload_type_has_no_init_function_has_no_accessor() {
    let demo = "package other.demo\n\
import other.parts.Widget\n\
interface Screen {\n\
  widget : Widget\n\
}\n";
    let parts = "package other.parts\n\
import other.extra.Level\n\
type Flag: integer [0..1]\n\
union Choice {\n\
  first: Level\n\
  second: Flag\n\
}\n\
interface Widget {\n\
  signal choice: Choice @10ms\n\
}\n";
    let extra = "package other.extra\n\
type Level: integer [0..100]\n";
    let mut packages =
        compile_unit(&[("demo", demo), ("parts", parts), ("extra", extra)]).into_iter();
    let (demo, parts, extra) = (
        packages.next().unwrap(),
        packages.next().unwrap(),
        packages.next().unwrap(),
    );
    let files = backend_files(&demo, &[&parts, &extra]);
    let source = &files[1].1;
    assert!(!source.contains("widget()"), "{source}");
    assert!(!source.contains("newWidgetClientView"), "{source}");
    assert!(
        source.contains("...$table_Screen.widget.instances.map(($number) => signalCheck(codec, { ...$table_other_parts_Widget.choice, iface: $number })),"),
        "{source}"
    );
}

/// A nested interface of another package that has no signal gets no check and
/// no capture of its table: the module writes no `signalChecks`, and an
/// interface of this package may spell the name that the capture would have.
///
/// Mutations: drop `self.has_signal_entries(nested)` in
/// `has_foreign_nested_signals` (the module writes an empty `signalChecks`), or
/// drop it from the filter of `captures` in `check_names` (the interface named
/// `other_parts_Widget` is refused).
#[test]
fn a_foreign_nested_interface_without_a_signal_has_no_check_and_no_capture() {
    let other = "package other.parts\n\
type Level: integer [0..100]\n\
interface Widget {\n\
  command setLevel(level: Level) @[..50ms]\n\
}\n";
    let outer = "package other.demo\n\
import other.parts.Widget\n\
type Gain: integer [0..10]\n\
interface Gauge {\n\
  command tune(gain: Gain) @[..50ms]\n\
}\n\
interface Screen {\n\
  widget : Widget\n\
}\n";
    let mut pair = pair(outer, other);
    interface(&mut pair.outer_model, "Gauge").identity =
        Some(v1::interface::Identity::Declared(v1::Spellings {
            declared: "other_parts_Widget".to_string(),
            ..Default::default()
        }));
    let source = pair.outer_module();
    assert!(!source.contains("signalChecks"), "{source}");
    assert!(
        !source.contains("$table_other_parts_Widget = other_parts_codec."),
        "{source}"
    );
    assert!(
        source.contains("other_parts_codec.newWidgetClientView("),
        "{source}"
    );
}

/// A nested member of an inline service body that names an interface of
/// another package imports the codec module of that package, and gets its
/// table, its view and its signal checks.
///
/// Mutation: leave the inline body out of `foreign_nested_packages`.
#[test]
fn a_foreign_nested_member_of_an_inline_service_imports_the_codec_module() {
    let outer = "package other.demo\n\
import other.parts.Widget\n\
service Rack {\n\
  widget : Widget\n\
}\n";
    let source = pair(outer, OTHER_PARTS).outer_module();
    for expected in [
        "import * as other_parts_codec from \"./other.parts.codec.js\"",
        "table: other_parts_codec.Widget },",
        "other_parts_codec.newWidgetClientView(",
        "export class RackClient {",
        "...$table_Rack.widget.instances.map(($number) => signalCheck(codec, { ...$table_other_parts_Widget.level, iface: $number })),",
    ] {
        assert!(source.contains(expected), "{expected}\n{source}");
    }
}

/// A module that nests an interface of a package the caller gave no model of
/// is refused, with the package named.
///
/// Mutation: return `Ok(None)` in place of the refusal in `foreign_target`.
#[test]
fn a_nested_interface_of_a_package_without_a_model_is_refused() {
    let pair = pair(SCREEN_OF_OTHER, OTHER_PARTS);
    let result = generate_codec_with(&pair.outer_model, &pair.outer, &[], "other.demo");
    let message = match result {
        Err(GenerateError::Unrepresentable(message)) => message,
        other => panic!("the member must be refused, got {other:?}"),
    };
    assert!(
        message.contains("`Screen.slots` in package `other.demo` nests")
            && message.contains("the models given hold no such package"),
        "{message}"
    );
}
