//! Generates the IR and codegen-model Rust types from the protobuf schemas at
//! build time.
//!
//! The v2 schema — `ir.proto`, the typl surface plus the ridl interaction
//! layer (ADR-0008 decision 8), and `system.proto`, the rsdl system layer
//! (rsdl reference §13) — is compiled with `protox`, a pure-Rust protobuf
//! front end, so the build needs no system `protoc` binary (ADR-0006 decision
//! 3). The resulting descriptor set is used three times, all from the one
//! `protox` compilation, so no two outputs can disagree: `prost-build` emits the Rust
//! types; `pbjson-build` generates the canonical protobuf JSON serde impls
//! for those types (ADR-0014 decision 14); and the set is written to
//! `OUT_DIR`, where `lib.rs` embeds it as the `prost-reflect` descriptor
//! pool behind prototext (ADR-0014 decision 7, amended by decision 14). The
//! v1 schema was removed when its last consumer moved to v2 and the
//! v0 schema was removed in the same way before it.
//!
//! `proto/ridl/codegen/v1/model.proto` — the lowered codegen model
//! (`ridl.codegen.v1`, the codegen model design note §3) —
//! `proto/ridl/codegen/v1/deployment.proto` — the deployment section of a
//! request (`docs/design/codegen-plugins.md`, section 7) — and
//! `proto/ridl/codegen/v1/plugin.proto` — the backend contract's request and
//! response over them (ADR-0020 decision 9) — are compiled in the same
//! `protox` call and registered with the same `pbjson-build` builder, so the
//! model and the request are written in the exact dialect ADR-0014 decision 14
//! fixes for the IR, and the schemas share one descriptor pool.

use std::error::Error;

use prost::Message;

fn main() -> Result<(), Box<dyn Error>> {
    let protos = [
        "proto/ridl/ir/v2/ir.proto",
        "proto/ridl/ir/v2/system.proto",
        "proto/ridl/codegen/v1/model.proto",
        "proto/ridl/codegen/v1/deployment.proto",
        "proto/ridl/codegen/v1/plugin.proto",
    ];
    let include = "proto";

    for proto in protos {
        println!("cargo:rerun-if-changed={proto}");
    }
    println!("cargo:rerun-if-changed={include}");

    let file_descriptors = protox::compile(protos, [include])?;
    let descriptor_bytes = file_descriptors.encode_to_vec();

    let out_dir = std::env::var("OUT_DIR")?;
    std::fs::write(
        std::path::Path::new(&out_dir).join("ir_descriptor.binpb"),
        &descriptor_bytes,
    )?;

    prost_build::Config::new()
        // Box the inline-scalar oneof member: an inline TypeDef is the
        // largest FieldType kind by far, and boxing it keeps FieldType (and
        // everything holding one) small. prost boxes the recursive
        // array/map members on its own; this one is not recursive, so it is
        // boxed explicitly. pbjson-build needs no matching configuration:
        // serde's blanket `Box<T>` impls cover the boxed member.
        .boxed(".ridl.ir.v2.FieldType.kind.inline_scalar")
        // The codegen model's two slot oneofs, for the same reason: a live
        // field and a live interaction are each far larger than the tombstone
        // beside them, and a slot list is one `Vec` of the larger of the two.
        // A nested slot is boxed for the same reason. prost boxes the
        // recursive members on its own; these are not recursive, so they are
        // boxed explicitly.
        .boxed(".ridl.codegen.v1.Slot.occupant.field")
        .boxed(".ridl.codegen.v1.InteractionSlot.occupant.interaction")
        .boxed(".ridl.codegen.v1.InteractionSlot.occupant.nested")
        // A struct field, for the same reason: with the doc links, `see` and
        // `since` (ADR-0026) a `Field` is far larger than the tombstone beside
        // it in a struct body, and clippy's `large_enum_variant` rejects the
        // unboxed oneof.
        .boxed(".ridl.ir.v2.StructMember.member.field")
        // The interaction shapes: with a size state per payload, a query
        // shape is far larger than the signal shape beside it.
        .boxed(".ridl.codegen.v1.Interaction.shape.query")
        .compile_fds(file_descriptors)?;

    // The canonical protobuf JSON serde impls (ADR-0014 decision 14), written
    // to `OUT_DIR` as `ridl.ir.v2.serde.rs` and included next to the types.
    // `emit_fields()` is decision 2's contract: a non-`optional` field holding
    // its default is emitted rather than skipped, a proto3 `optional` field is
    // still gated on `is_some()`, and `null` never appears. Constraint
    // uses the empty-list exception below. `retain_enum_prefix()` governs
    // the assumed Rust variant naming (not the JSON) and breaks compilation against prost's
    // prefix-stripped variants, and `ignore_unknown_fields()` must stay unset
    // so the generated deserializer keeps rejecting unknown fields — the
    // strictness ADR-0014 decision 11's conformance test relies on.
    let constraints = [".ridl.ir.v2.Constraint", ".ridl.codegen.v1.Constraint"];
    pbjson_build::Builder::new()
        .register_descriptors(&descriptor_bytes)?
        .exclude(constraints)
        .emit_fields()
        .build(&[".ridl.ir.v2", ".ridl.codegen.v1"])?;

    // Constraint's other fields are optional. Generating it without
    // emit_fields omits only an empty matches list, preserving pre-match JSON
    // and baseline fingerprints (IR specification section 3).
    let constraint_dir = std::path::Path::new(&out_dir).join("constraints");
    std::fs::create_dir_all(&constraint_dir)?;
    pbjson_build::Builder::new()
        .register_descriptors(&descriptor_bytes)?
        .out_dir(constraint_dir)
        .build(&constraints)?;

    Ok(())
}
