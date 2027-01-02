//! The interface-shape walk guard.
//!
//! `ridl_ir::v2::Package::interfaces` and `ridl_syntax::ast::SourceFile::
//! interfaces()` are **not** the complete set of interface bodies: a `service`
//! declared with an inline body carries a full interface that lives outside
//! both. Six defects with that one cause were found independently in the
//! interaction layer — observer-stub lowering, both backends' transport
//! identity, `ridl test`'s report, the Rust backend's collision check, and the
//! desk check's span index. `Package::shapes()` and `SourceFile::shapes()` are
//! the walks that see both.
//!
//! Two scans run here, over every `.rs` file in the workspace:
//!
//! 1. [`every_direct_interfaces_read_is_justified`] — a direct `.interfaces`
//!    access, compared against [`ALLOWED`].
//! 2. [`every_read_of_an_inline_shapes_empty_fields_is_justified`] — a read of
//!    `.interface.name` or `.interface.visibility` **through**
//!    `InterfaceShape`, compared against [`ALLOWED_EMPTY_FIELD_READS`]. Taking
//!    the sanctioned walk and then reading the raw body's `name` or
//!    `visibility` is the one bypass that looks completely ordinary, because
//!    `shape.interface.interactions` is the idiomatic access at almost every
//!    converted site — so `shape.interface.name` is a slip, not a scheme.
//!
//! **What these guards catch, and what they do not.** They catch a file that
//! becomes a direct reader without being justified, and a change to the number
//! of matching *lines* in an already-listed file. Three limits are worth
//! stating plainly, because a guard whose reach is overstated is how the next
//! person stops checking:
//!
//! - The unit is a **line**, not an occurrence. Appending a second read to a
//!   line that already matches changes no count.
//! - They do not follow a value. A `&v2::Interface` handed down to a leaf
//!   function can be read there under any local name, which no textual scan
//!   sees. That is why the two backends take the authoritative visibility from
//!   `InterfaceShape::visibility` at the top of the walk and carry it in
//!   `Names`, instead of leaving the leaf to read the field it was handed.
//! - Like any allowlist, they are defeated by the plausible edit of adding
//!   your own file to the table — a reviewer proved exactly that during this
//!   epic.
//!
//! They narrow the bug class; they do not close it. The structural close is
//! `shapes()` being the obvious thing to reach for, which is what the doc
//! comments on both helpers exist to make true.

use std::path::{Path, PathBuf};

/// A site allowed to touch a guarded spelling directly: the relative path, how
/// many non-comment **lines** in it do so, and why that is not a `shapes()`
/// walk.
struct Allowed {
    path: &'static str,
    lines: usize,
    #[allow(dead_code, reason = "the reason is documentation for a human reader")]
    why: &'static str,
}

const ALLOWED: &[Allowed] = &[
    Allowed {
        path: "crates/ridl-backend-flatbuffers/tests/model_drift.rs",
        lines: 1,
        why: "the read is of `ridl_ir::codegen::v1::Model::interfaces`, not of \
              `Package::interfaces`: the model's list is lowered from \
              `Package::shapes()` and already holds an inline shape, which is \
              what the drift test compares the emitted identity tables against",
    },
    Allowed {
        path: "crates/ridl-backend-flatbuffers/tests/stability.rs",
        lines: 4,
        why: "the stability property's mutations edit the generated fixture's \
              one interface in place, which needs `&mut` access `shapes()` \
              cannot yield; the fixture declares no service, so the named \
              store is the complete set",
    },
    Allowed {
        path: "crates/ridl-backend-proto/tests/model_drift.rs",
        lines: 1,
        why: "the read is of `ridl_ir::codegen::v1::Model::interfaces`, not of \
              `Package::interfaces`: the model's list is lowered from \
              `Package::shapes()` and already holds an inline shape, which is \
              what the drift test compares the emitted identity tables against",
    },
    Allowed {
        path: "crates/ridl-backend-proto/tests/refusal_order.rs",
        lines: 1,
        why: "a test sets the ordinal of an interaction of the one interface \
              its source declares, which needs `&mut` access `shapes()` cannot \
              yield; the source declares no service",
    },
    Allowed {
        path: "crates/ridl-backend-proto/tests/stability.rs",
        lines: 4,
        why: "the stability property's mutations edit the generated fixture's \
              one interface in place, which needs `&mut` access `shapes()` \
              cannot yield; the fixture declares no service, so the named \
              store is the complete set",
    },
    Allowed {
        path: "crates/ridl-backend-rust/src/clauses.rs",
        lines: 5,
        why: "test fixtures: one reads the one interface its package declares, \
              which declares no service, so the named store is the complete \
              set; four empty the interface store of a foreign package that \
              only supplies a scalar",
    },
    Allowed {
        path: "crates/ridl-backend-rust/src/descriptors.rs",
        lines: 1,
        why: "the read is of `ridl_ir::codegen::v1::Model::interfaces`, not of \
              `Package::interfaces`: this backend reads the lowered \
              model, whose list is `Package::shapes()` order and \
              already holds an inline shape, which this walk handles like a \
              declared interface",
    },
    Allowed {
        path: "crates/ridl-backend-rust/src/docs.rs",
        lines: 1,
        why: "the read is of `ridl_ir::codegen::v1::Model::interfaces`, for \
              the reason the descriptor layer's is: a doc link to an \
              interface resolves against the lowered model's list, and an \
              inline shape resolves under the service's declared name",
    },
    Allowed {
        path: "crates/ridl-backend-rust/src/face.rs",
        lines: 1,
        why: "the read is of `ridl_ir::codegen::v1::Model::interfaces`, for \
              the reason the descriptor layer's is",
    },
    Allowed {
        path: "crates/ridl-backend-rust/src/attach.rs",
        lines: 7,
        why: "three reads are of `ComponentInterfaces::interfaces`, the \
              interfaces a component uses, not of `Package::interfaces`; two \
              test lines push an entry to a `Region::interfaces` list; and \
              two test lines write the numbers of the declared interfaces of \
              a fixture package, whose nested interface and outer interface \
              are both declared, so no inline shape is missed",
    },
    Allowed {
        path: "crates/ridl-ir/src/codegen/proto3_names.rs",
        lines: 1,
        why: "the read is of `ridl_ir::codegen::v1::Model::interfaces`, which \
              is lowered from `Package::shapes()` and already holds an inline \
              shape: the proto3 name check claims one ordinal table per shape",
    },
    Allowed {
        path: "crates/ridl-ir/src/codegen/uses.rs",
        lines: 11,
        why: "the reads are of `RegionInterface` lists and of \
              `ComponentInterfaces::interfaces`, the interfaces a component \
              uses; none is a package's declared interface list",
    },
    Allowed {
        path: "crates/ridl-rt/src/attach.rs",
        lines: 1,
        why: "a test reads the `interfaces` field of an attach table entry \
              of a component, which is no package's interface list",
    },
    Allowed {
        path: "crates/ridlc/src/lib.rs",
        lines: 1,
        why: "the read is of `ComponentInterfaces::interfaces`, the interfaces \
              a component uses, not of `Package::interfaces`",
    },
    Allowed {
        path: "crates/ridl-backend-rust/src/claims.rs",
        lines: 1,
        why: "a test fixture: a unit test hands the claim table the one \
              interface of a hand-written `ridl_ir::codegen::v1::Model`",
    },
    Allowed {
        path: "crates/ridl-backend-rust/src/lib.rs",
        lines: 6,
        why: "every read is of `ridl_ir::codegen::v1::Model::interfaces`, \
              for the reason the descriptor layer's is: the pipeline's \
              per-interface walk, `generate_face_with` handing every \
              interface to the claim table, which claims the names of an \
              inline shape as it does for a declared interface, and three \
              walks for nested members: `generate_pipeline`'s test for a \
              nested member and its walk for an outer that nests a skipped \
              interface, and `skipped_interfaces`' walk of each package's \
              model; and the check of the length of every interface hash; \
              the model is lowered from `Package::shapes()`, so an \
              inline service body is an element of each list (the encoding \
              alias's collision check, an earlier read, was retired with the \
              alias on 2026-09-29, and so was the pipeline's separate check \
              that every shape carries its name, which the walk makes itself)",
    },
    Allowed {
        path: "crates/ridl-backend-rust/src/tests.rs",
        lines: 2,
        why: "a test asserting how many named interfaces one fixture lowers to, \
              and a transcode test that clears one command's proto3 request \
              size on a fixture's lowered model",
    },
    Allowed {
        path: "crates/ridl-backend-rust/src/codec_proto3.rs",
        lines: 1,
        why: "the read is of `ridl_ir::codegen::v1::Model::interfaces`, for the \
              reason the descriptor layer's is: the proto3 codec's root walk \
              over the lowered model, which visits an inline shape as well, \
              because the FlatBuffers projection roots every induced tuple \
              that crosses the wire whatever its interface's identity",
    },
    Allowed {
        path: "crates/ridl-backend-rust/tests/float_clauses.rs",
        lines: 4,
        why: "test fixtures: each test finds or edits the one declared \
              interface of its package, or of the model lowered from it, \
              and the package declares no service",
    },
    Allowed {
        path: "crates/ridl-backend-rust/tests/descriptor_generation.rs",
        lines: 8,
        why: "the read is of `ridl_ir::codegen::v1::Model::interfaces`, not of \
              `Package::interfaces`: the model's list is lowered from \
              `Package::shapes()`, and the test finds the named `Cabin` \
              interface in it to check a streamed reply's reservation; the second \
              read is a test fixture edit of `Package::interfaces`, which \
              sets a bound on the first timed signal of all interfaces to \
              show that the generator refuses it; the others edit or find \
              interfaces of the lowered model to check the emitted hash",
    },
    Allowed {
        path: "crates/ridl-backend-rust/tests/face_generation.rs",
        lines: 6,
        why: "a test fixture: each test finds a named, declared interface of \
              a compiled package (`Docs`, to set the limit of one stream member \
              and check the stream limit the face emits; `Docs` and `Log`, to \
              raise the limit of one stream member above the default ceiling; \
              `Screen`, to edit the instance numbers of its nested member), \
              never an inline body",
    },
    Allowed {
        path: "crates/ridl-backend-rust/tests/induced_call_refusals.rs",
        lines: 1,
        why: "a test fixture: a compiled package's named interface is moved \
              into a service's inline shape to build the service-shape case",
    },
    Allowed {
        path: "crates/ridl-backend-rust/tests/proto3_conformance.rs",
        lines: 1,
        why: "a test asserting which named interfaces the conformance fixture \
              declares; the fixture declares no service, so the named store \
              is the complete set",
    },
    Allowed {
        path: "crates/ridl-backend-rust/tests/proto3_roundtrip.rs",
        lines: 1,
        why: "the read is of `ridl_ir::codegen::v1::Model::interfaces`, \
              collecting every interaction root the lowered model names, \
              which holds an inline shape already",
    },
    Allowed {
        path: "crates/ridl-core/src/catalog_history.rs",
        lines: 1,
        why: "the suffix of the `<unit>.interfaces` file name",
    },
    Allowed {
        path: "crates/ridl-core/src/package.rs",
        lines: 1,
        why: "`package_names` collects every declaration name of the \
              package, a service's declared name included, so that a local \
              declaration shadows an import of the same name",
    },
    Allowed {
        path: "crates/ridl-descriptor/src/generated.rs",
        lines: 3,
        why: "the planus-generated accessors for the catalog descriptor's own \
              `Catalog.interfaces` field, not a read of `Package::interfaces`",
    },
    Allowed {
        path: "crates/ridl-descriptor/src/deployment.rs",
        lines: 1,
        why: "`verify` walking the deployment descriptor's own `interfaces` vector in a buffer, not a read of `Package::interfaces`",
    },
    Allowed {
        path: "crates/ridl-descriptor/src/deployment/describe.rs",
        lines: 1,
        why: "`to_json` reading the deployment descriptor's own `interfaces` vector through the planus accessor, not a read of `Package::interfaces`",
    },
    Allowed {
        path: "crates/ridl-descriptor/src/deployment/generated.rs",
        lines: 3,
        why: "the planus-generated accessors for the deployment descriptor's own `Deployment.interfaces` field, not a read of `Package::interfaces`",
    },
    Allowed {
        path: "crates/ridl-descriptor/src/deployment/lower.rs",
        lines: 4,
        why: "`lower` reading the interface lists of the regions of the system IR, which are already resolved, and `instance_rows` reading the `interfaces` vector of a verified catalog descriptor; neither is a read of `Package::interfaces`",
    },
    Allowed {
        path: "crates/ridl-descriptor/tests/deployment_lower.rs",
        lines: 1,
        why: "a test asserting the length of the lowered deployment descriptor's own `interfaces` field, not a read of `Package::interfaces`",
    },
    Allowed {
        path: "crates/ridl-descriptor/tests/deployment_lower_content.rs",
        lines: 8,
        why: "test fixtures adding or editing interfaces of the regions of a hand-built system, and tests reading the `interfaces` rows of a lowered deployment descriptor, not a read of `Package::interfaces`",
    },
    Allowed {
        path: "crates/ridl-descriptor/tests/deployment_common.rs",
        lines: 2,
        why: "a test builder adding rows to a deployment descriptor's own `interfaces` field, not a read of `Package::interfaces`",
    },
    Allowed {
        path: "crates/ridl-descriptor/tests/deployment_round_trip.rs",
        lines: 2,
        why: "a test reading the interface rows of a deployment descriptor, not a read of `Package::interfaces`",
    },
    Allowed {
        path: "crates/ridl-descriptor/tests/deployment_verify.rs",
        lines: 2,
        why: "a test reading and setting the interface rows of a deployment descriptor, not a read of `Package::interfaces`",
    },
    Allowed {
        path: "crates/ridl-descriptor/src/describe.rs",
        lines: 1,
        why: "`to_json` reading the descriptor's own `interfaces` vector \
              through the planus accessor, not a read of `Package::interfaces`; \
              the descriptor already holds every shape, inline ones included, \
              because `lower` walks `Package::shapes()`",
    },
    Allowed {
        path: "crates/ridl-descriptor/src/acceptance.rs",
        lines: 1,
        why: "the acceptance rule reads the verified catalog descriptor rows",
    },
    Allowed {
        path: "crates/ridl-descriptor/tests/acceptance.rs",
        lines: 3,
        why: "the test reads the platform and app tables in the JSON vectors",
    },
    Allowed {
        path: "crates/ridl-descriptor/src/lib.rs",
        lines: 1,
        why: "`verify` walking the catalog descriptor's own `Catalog.interfaces` \
              field in a buffer, not a read of `Package::interfaces`",
    },
    Allowed {
        path: "crates/ridl-descriptor/tests/golden_hash.rs",
        lines: 1,
        why: "a test fixture that numbers the corpus package's named \
              interfaces, then its services' inline shapes, before it pins \
              the hash; the hash itself walks `shapes()`",
    },
    Allowed {
        path: "crates/ridl-descriptor/tests/lower.rs",
        lines: 25,
        why: "the `vehicle()` helper, and four tests, each reading the catalog \
              descriptor's own `Catalog.interfaces` field back out of a \
              buffer, a test that zeroes the number of the one interface its \
              package declares, a test that sets a limit on the one command \
              of the IR package it lowers, and a test that removes the \
              payload of a fixed member of the one interface its package \
              declares; for nested members, two helpers that read the catalog \
              descriptor's own `Catalog.interfaces` field back out of a \
              buffer, and fixtures that edit the instance numbers of a named \
              interface's nested member, move a named interface to another \
              package, retarget its members, or add named interfaces to a \
              package; and two tests that compare the interface hashes of the \
              descriptor's rows with those of the codegen model's own \
              `Model.interfaces` field; the lowering itself walks `shapes()`",
    },
    Allowed {
        path: "crates/ridl-descriptor/tests/round_trip.rs",
        lines: 5,
        why: "tests reading the catalog descriptor's own `Catalog.interfaces` \
              field, once back out of a buffer and four times on the owned \
              builder they mutate (two of them to add the rows of nested \
              instances), not a read of `Package::interfaces`",
    },
    Allowed {
        path: "crates/ridl-descriptor/tests/verify.rs",
        lines: 7,
        why: "test cases naming or walking the catalog descriptor's own \
              `Catalog.interfaces` field, one in a descriptor written before \
              streams and three that edit the interface hashes of an owned \
              catalog, not a read of `Package::interfaces`",
    },
    Allowed {
        path: "crates/ridl-transport-ws/src/server/descriptor.rs",
        lines: 1,
        why: "`MemberTable::from_descriptor` walking the catalog descriptor's own \
              `Catalog.interfaces` field in a verified buffer, not a read of \
              `Package::interfaces`",
    },
    Allowed {
        path: "crates/ridl-transport-ws/tests/debug_gateway.rs",
        lines: 5,
        why: "tests edit the owned catalog descriptor's `Catalog.interfaces` field, not `Package::interfaces`",
    },
    Allowed {
        path: "crates/ridl-transport-ws/examples/support/debug_gateway.rs",
        lines: 2,
        why: "tests edit the owned catalog descriptor's `Catalog.interfaces` field to verify copied member limits and the copied strict period",
    },
    Allowed {
        path: "crates/ridl-transport-ws/tests/descriptor.rs",
        lines: 15,
        why: "a test fixture building and editing the owned descriptor \
              `Catalog.interfaces` field, not a read of `Package::interfaces`",
    },
    Allowed {
        path: "crates/ridl/src/baseline.rs",
        lines: 2,
        why: "a publication test writes a file with the name of a \
              `<unit>.interfaces` file",
    },
    Allowed {
        path: "crates/ridl/src/main.rs",
        lines: 1,
        why: "a unit test sets the `provisional` flag of one interface in a \
              package it built itself, not a read of `Package::interfaces`",
    },
    Allowed {
        path: "crates/ridl/tests/baseline_desk.rs",
        lines: 1,
        why: "the name of a published `<unit>.interfaces` file",
    },
    Allowed {
        path: "crates/ridl/tests/baseline_gate.rs",
        lines: 3,
        why: "tests set the `provisional` flag of interfaces in a snapshot \
              they read back and rewrite, not a read of `Package::interfaces`",
    },
    Allowed {
        path: "crates/ridl/tests/describe_cli.rs",
        lines: 1,
        why: "a test reading the catalog descriptor's own `Catalog.interfaces` \
              field back out of a buffer that `ridl build --emit catalog` \
              wrote, not a read of `Package::interfaces`",
    },
    Allowed {
        path: "crates/ridl-ir/src/catalog_hash.rs",
        lines: 73,
        why: "the reduced unit's own `interfaces` field, which the hash \
              fills from a `shapes()` walk over every package of the unit, or \
              from one shape and the shapes it nests, sorts and blanks; `CompatibleHashes`'s own \
              map of hashes by interface number; the rest are test fixtures that build or \
              edit a package's named interfaces, or read the reduced unit's \
              field back",
    },
    Allowed {
        path: "crates/ridl-ir/src/codegen/deployment.rs",
        lines: 17,
        why: "three production lines read the region map's own \
              `Region.interfaces` field in the lowered system, which the \
              rsdl lowering already filled from a `shapes()` walk, not \
              `Package::interfaces`; the emitter reaches a package's \
              interface bodies through `shapes()`. One test line reads the \
              emitted section's own `Region.interfaces`. The other thirteen \
              are test fixtures editing a package's named interfaces and a \
              fixture system's region map — interface numbers, member \
              ordinals, member kinds, the provisional flag, and moving an \
              interface into a service's inline shape",
    },
    Allowed {
        path: "crates/ridl-ir/src/class.rs",
        lines: 1,
        why: "the interaction-class check walks the codegen model's own \
              `Model.interfaces` field, which the model lowering already \
              filled from a `shapes()` walk; the package side of the same \
              check is a `shapes()` walk",
    },
    Allowed {
        path: "crates/ridl-ir/src/codegen/lower.rs",
        lines: 1,
        why: "the root set of the FlatBuffers projection reads the codegen \
              model's own `Model.interfaces` field, which the lowering just \
              filled from a `shapes()` walk, to collect the induced request \
              and reply tuples the lowering recorded on each interaction",
    },
    Allowed {
        path: "crates/ridl-ir/src/codegen/tests.rs",
        lines: 14,
        why: "the global-service-name test reads the model interface identity; \
              one test fixture sets a package's named interfaces and reads \
              the lowered model's own `Model.interfaces` field back, to pin \
              that the model copies the interaction's family and an intent \
              command's shape; a third walks the same fixture's interfaces to \
              retype one member's payload, so that a `fixed` member with an \
              unbounded payload can be built from the fixture the budget \
              tests already use; a fourth finds the call fixture's one named \
              interface by name, so that a test can extend it with an \
              interaction shape the fixture does not hold; a fifth sets a \
              limit on one named interaction of the budget fixture, to pin \
              that the model copies it; the sixth and seventh read the lowered \
              model's own `Model.interfaces` field, which the lowering filled \
              from a `shapes()` walk, to find the stream fixture's members; \
              an eighth test fixture sets a package's named interface to \
              build a call with only a stream parameter; three nested-member \
              tests edit or replace a member of the fixture's second named \
              interface, a fourth reads the lowered model's own \
              `Model.interfaces` field to find the inline service's shape; \
              and a fifth replaces the members of the fixture's nested \
              interface, to pin the stream forms of the nested target",
    },
    Allowed {
        path: "crates/ridl-ir/src/lib.rs",
        lines: 9,
        why: "the IR-side `shapes()` helper itself; `referenced_packages`, \
              which reads `Service.shape` directly because it must record \
              the qualifier of a cross-package `interface_ref` — a value \
              `shapes()` yields nothing for — and reaches an inline \
              shape's interactions through that same match; plus seven \
              test lines reaching into the named-interface store \
              `shapes()` builds from, four of them the identity round \
              trip and the pre-lock snapshot test, which set and \
              read `number` and `provisional` on a fixture's first \
              interface",
    },
    Allowed {
        path: "crates/ridl-loopback/src/node.rs",
        lines: 4,
        why: "the node reads catalog descriptor timings and tests set hashes \
              and nested instance metadata on owned catalog descriptor rows",
    },
    Allowed {
        path: "crates/ridl-mcp/src/metrics.rs",
        lines: 1,
        why: "the metrics tool reports declared interfaces with qualified names \
              and the shared cohesion groups; the approved design-lints spec \
              sections 4.4 and 6 exclude service inline shapes from this metric",
    },
    Allowed {
        path: "crates/ridl-sem/src/check.rs",
        lines: 16,
        why: "the lowering that PRODUCES `Package.interfaces` (a service's \
              inline shape is produced by `lower_service_inline` into its \
              `Service.shapes` slot); the numbering fold of `check_package`, \
              which writes each shape's number through `&mut` access \
              `shapes()` cannot yield and walks the inline shapes of \
              `Service.shapes` beside it; `interface_member_names`, which \
              walks `SourceFile::interfaces()` to find one interface a \
              resolved symbol already points at — an inline shape has no \
              symbol, so the RIDL-144 walk cannot need `shapes()`; plus \
              thirteen test assertions over the named store (four of them \
              find a declared interface of a nested-member fixture by name)",
    },
    Allowed {
        path: "crates/ridl-sem/src/check/nested.rs",
        lines: 1,
        why: "`nested_targets` finds the body of an interface that a resolved \
              symbol already points at — the target of a nested member is a \
              declared interface by construction, and an inline shape has no \
              symbol, so the RIDL-159 and cycle walks cannot need `shapes()`",
    },
    Allowed {
        path: "crates/ridl-sem/src/rsdl/lower.rs",
        lines: 1,
        why: "a test reading the lowered system's own `Region.interfaces` \
              field to state the interface numbers its fixture lock pins, \
              not a read of `Package::interfaces`",
    },
    Allowed {
        path: "crates/ridl-sem/src/timing.rs",
        lines: 1,
        why: "a test helper taking the one interface its fixture declares",
    },
    Allowed {
        path: "crates/ridl-syntax/src/ast.rs",
        lines: 1,
        why: "the AST-side helper itself",
    },
    Allowed {
        path: "crates/ridlc/src/design_lints/cohesion.rs",
        lines: 1,
        why: "the cohesion lint measures declared interfaces only, as required \
              by the approved design-lints spec section 4.4; service inline \
              shapes are outside this check's scope",
    },
    Allowed {
        path: "crates/ridl-backend-ts/src/codec/clashes.rs",
        lines: 1,
        why: "the read is of `ridl_ir::codegen::v1::Model::interfaces`, which \
              is lowered from `Package::shapes()`: the check names the identity \
              enum of every shape, an inline one included",
    },
    Allowed {
        path: "crates/ridl-backend-ts/src/codec.rs",
        lines: 18,
        why: "the reads are of `ridl_ir::codegen::v1::Model::interfaces`, not \
              of `Package::interfaces`: the model's list is lowered from \
              `Package::shapes()`, so the codec module's interface tables and \
              the interaction paths of its induced tuples cover an inline \
              shape. The reads that find a nested interface or the packages \
              that a nested member names walk the same list, in the model of \
              the package that nests or in the model of the package that \
              declares the interface. One read checks that every shape of the \
              list carries its declared name. One read refuses the \
              interface names that the codec module cannot declare",
    },
    Allowed {
        path: "crates/ridl-backend-ts/src/contract.rs",
        lines: 1,
        why: "the read is of `ridl_ir::codegen::v1::Model::interfaces`, not of \
              `Package::interfaces`: the model's list is lowered from \
              `Package::shapes()`, and the walk finds the packages that a \
              nested member of a declared interface names",
    },
    Allowed {
        path: "crates/ridl-backend-ts/examples/untimed_fixture.rs",
        lines: 1,
        why: "a fixture generator over `ridl_ir::codegen::v1::Model::interfaces`, \
              which is lowered from `Package::shapes()` and so holds an inline \
              shape too: it edits the lowered model to remove the timing of \
              every call",
    },
    Allowed {
        path: "crates/ridl-backend-ts/tests/codec.rs",
        lines: 29,
        why: "a test fixture over `ridl_ir::codegen::v1::Model::interfaces`, \
              which is lowered from `Package::shapes()` and so holds an inline \
              shape too: the tests edit and rename the lowered model's \
              interfaces to build refused shapes, compare every streamed entry \
              with its model address, isolate stream-only cases by removing \
              unrelated interfaces or slots, and give an interface of one \
              package the number of an interface of another",
    },
    Allowed {
        path: "crates/ridlc/src/design_lints/limits.rs",
        lines: 2,
        why: "one read is of `ridl_ir::codegen::v1::Model::interfaces`, not of \
              `Package::interfaces`: the model's list is lowered from \
              `Package::shapes()`, so the check pairs each shape with the model \
              interface at the same position and an inline shape is covered. \
              The other is the mutable walk of `annotate_limits`, which chains \
              `Package::interfaces` with the inline shapes of the services, \
              because `Package::shapes()` has no mutable form",
    },
    Allowed {
        path: "crates/ridlc/tests/cabin_example.rs",
        lines: 1,
        why: "the read is of the deployment region's interface list \
              (`Region::interfaces`), not of `Package::interfaces`",
    },
    Allowed {
        path: "crates/ridlc/tests/cli.rs",
        lines: 1,
        why: "the read is of the catalog descriptor's own `Catalog.interfaces` \
              field, read back from the file `--emit catalog` wrote",
    },
    Allowed {
        path: "crates/ridlc/tests/codegen_model.rs",
        lines: 5,
        why: "the reads are of `ridl_ir::codegen::v1::Model::interfaces`, not \
              of `Package::interfaces`: the model's list is lowered from \
              `Package::shapes()` and already holds an inline shape. One test \
              asserts exactly that correspondence, and another compares the \
              interface hashes with those of the catalog descriptor's own \
              `Catalog.interfaces` field",
    },
    Allowed {
        path: "crates/ridlc/tests/corpus.rs",
        lines: 1,
        why: "a test reading one slot out of a single-interface fixture",
    },
    Allowed {
        path: "crates/ridlc/tests/design_lints.rs",
        lines: 8,
        why: "cohesion fixtures read or clone their single declared interface \
              to test the public grouping function and the group-count \
              boundary below the threshold, and mutate the standard package's \
              declared interface to test its exclusion; the inline service \
              exclusion fixture is checked separately through the pass",
    },
    Allowed {
        path: "crates/ridlc/tests/interface_acceptance.rs",
        lines: 1,
        why: "the test finds an app interface in a compiled catalog descriptor",
    },
    Allowed {
        path: "crates/ridlc/tests/layout.rs",
        lines: 1,
        why: "the read is of the codegen model's interface list \
              (`Model::interfaces`), not of `Package::interfaces`",
    },
    Allowed {
        path: "crates/ridlc/tests/totality.rs",
        lines: 1,
        why: "an emptiness assertion over both stores in a malformed-input \
              sweep",
    },
    Allowed {
        path: "crates/ridl-diff/src/interface_verdict.rs",
        lines: 5,
        why: "tests edit the named interfaces of a fixture package they built; \
              the comparison itself walks `shapes()`",
    },
    Allowed {
        path: "crates/ridl-diff/src/tests.rs",
        lines: 24,
        why: "a test mutating one fixture interface, two lines in the \
              name-stability test indexing into the single fixture interface \
              both the old and new packages share, three lines in the \
              doc-field tests editing the single fixture interface or its \
              one interaction, and seven lines in the podbuf inline-use tests \
              setting a fixture package's named interfaces: two existing \
              local-use helpers and five remote-growth fixtures for exact \
              array roots, producer-sized roots, induced request/reply \
              tuples, signal/event roots, and an unresolved payload root; \
              these fixtures declare no \
              service, and the assignments construct the named store \
              rather than walk interface shapes; two more lines in the \
              remote-width stream fixtures set the consumer package's \
              named interfaces the same way; two more lines set a fixture \
              package's named interfaces in the remote strict-append fixtures; \
              one more line does the same in the remote closed-enum fixtures; \
              five more lines set a fixture package's named interfaces in the \
              remote rename and kind-change fixtures; one more line does the same \
              in the stream-element kind-change fixture",
    },
    Allowed {
        path: "crates/ridl-diff/src/unit_verdict.rs",
        lines: 6,
        why: "tests appending an interaction to, or setting the number and \
              the provisional flag of, the single fixture interface of a \
              package to provoke a verdict",
    },
    Allowed {
        path: "crates/ridl-diff/tests/contracts.rs",
        lines: 7,
        why: "tests setting the number and the provisional flag of the single \
              fixture interface, adding a second one, retiring one, editing one \
              clause, and comparing the reduced interfaces of two fixtures",
    },
    Allowed {
        path: "crates/ridl/tests/catalog_chain.rs",
        lines: 1,
        why: "a test removing the clause tree of the single fixture interface, \
              to write a snapshot as an earlier release did",
    },
    Allowed {
        path: "crates/ridl-diff/src/classify/classify_tests.rs",
        lines: 21,
        why: "tests mutating fixture interfaces to provoke each category",
    },
    Allowed {
        path: "crates/ridl-backend-rust/tests/face_compile.rs",
        lines: 3,
        why: "two tests and one helper edit the lowered model's own \
              `Model.interfaces` field, which the lowering filled from a \
              `shapes()` walk, to clear the instances of every nested member \
              or to add one more instance",
    },
    Allowed {
        path: "crates/ridl-descriptor/src/lower.rs",
        lines: 1,
        why: "`nested_target` finds the target of a nested member among the \
              declared interfaces of its package: the checker refuses a \
              member whose type names a service (RIDL-164), so the target is \
              never an inline service body; the rows themselves come from a \
              `shapes()` walk",
    },
    Allowed {
        path: "crates/ridl-ir/src/codegen/resolve.rs",
        lines: 1,
        why: "`Scope::resolve_interface` finds the target of a nested member \
              among the declared interfaces of its package: the checker \
              refuses a member whose type names a service (RIDL-164), so the \
              target is never an inline service body",
    },
    Allowed {
        path: "crates/ridl/tests/interface_history.rs",
        lines: 20,
        why: "the name of the `demo.interfaces` file, the catalog \
              descriptor's own `Catalog.interfaces` and the codegen model's \
              own `Model.interfaces` read back from built files, and a test \
              that edits the one interface of a published snapshot",
    },
    Allowed {
        path: "crates/ridl/tests/nested_refusal.rs",
        lines: 1,
        why: "a test reads the catalog descriptor's own `Catalog.interfaces` \
              field back out of the built file, not `Package::interfaces`",
    },
    Allowed {
        path: "crates/ridlc-gen-rust/src/main.rs",
        lines: 1,
        why: "the read is of `ridl_ir::codegen::v1::Model::interfaces`, not \
              of `Package::interfaces`: the model's list is lowered from \
              `Package::shapes()`, so the refusal of a nested member of \
              another package also covers an inline service shape",
    },
];

/// The workspace root — the parent of the `xtask` crate directory.
fn workspace_root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .expect("xtask sits in the workspace root")
        .to_path_buf()
}

/// Every `.rs` file under the workspace's source trees, as a path relative to
/// the workspace root, in a deterministic order. `target/` is skipped: it holds
/// generated code no author edits.
fn rust_sources(root: &Path) -> Vec<String> {
    let mut files = Vec::new();
    let mut stack: Vec<PathBuf> = ["crates", "xtask"]
        .iter()
        .map(|dir| root.join(dir))
        .collect();
    while let Some(current) = stack.pop() {
        let Ok(entries) = std::fs::read_dir(&current) else {
            continue;
        };
        for entry in entries.flatten() {
            let path = entry.path();
            if path.is_dir() {
                if path.file_name().is_some_and(|name| name == "target") {
                    continue;
                }
                stack.push(path);
            } else if path.extension().is_some_and(|ext| ext == "rs") {
                let relative = path
                    .strip_prefix(root)
                    .expect("every scanned path is under the workspace root");
                files.push(relative.to_string_lossy().replace('\\', "/"));
            }
        }
    }
    files.sort();
    files
}

/// Reads of an inline shape's empty-by-construction **name**, taken through
/// [`InterfaceShape`] rather than around it. There is no legitimate one:
/// `shape.name` is the identity every consumer wants.
const ALLOWED_NAME_READS: &[Allowed] = &[];

/// Reads of an inline shape's unspecified-by-construction **visibility**,
/// taken through [`InterfaceShape`].
///
/// `InterfaceShape.interface` is a public field — it has to be, because every
/// leaf in the workspace (`emit_interface`, `member_hints`, `slots`,
/// `live_interactions`) is typed on `&v2::Interface` — so these two spellings
/// are what make the sanctioned walk yield the wrong answer.
const ALLOWED_VISIBILITY_READS: &[Allowed] = &[Allowed {
    path: "crates/ridl-ir/src/lib.rs",
    lines: 3,
    why: "`InterfaceShape::visibility` itself, which falls back to the \
          interface's own field for a NAMED interface, where it IS the \
          authoritative one; plus the two assertions that pin the trap — one \
          that an inline shape's field really is unspecified, one that the \
          accessor does not return it",
}];

/// What a failure of either empty-field scan should tell an author.
const EMPTY_FIELD_ADVICE: &str = "\
An inline shape's `Interface.name` is \"\" and its `Interface.visibility` is \
VISIBILITY_UNSPECIFIED, both by construction (ridl §14.5). Reading either \
through `InterfaceShape` defeats the walk that exists to avoid them: use \
`shape.name` for the identity — the interface's own name, or the owning \
service's global name — and `shape.visibility()` for the authoritative \
visibility, which is the owning `Service`'s for an inline shape.";

/// The guarded spellings: the needle, the table justifying it, and what the
/// failure should tell an author.
struct Scan {
    needle: &'static str,
    allowed: &'static [Allowed],
    advice: &'static str,
}

/// How many non-comment lines of `text` contain `needle`.
///
/// Comment lines are excluded because the traps are documented in prose all
/// over the workspace, and prose is not a reader. A line of code is never
/// inside a `//` comment in Rust, so nothing that could be a reader is skipped.
/// The unit is the line, not the occurrence: two reads on one line count once.
fn matching_lines(text: &str, needle: &str) -> usize {
    text.lines()
        .filter(|line| {
            let trimmed = line.trim_start();
            !trimmed.starts_with("//") && trimmed.contains(needle)
        })
        .count()
}

/// Runs one scan over the workspace and compares it against its table.
#[track_caller]
fn assert_scan(scan: &Scan) {
    let root = workspace_root();
    let guard_file = "xtask/tests/shape_walk.rs";

    let mut found: Vec<(String, usize)> = Vec::new();
    for relative in rust_sources(&root) {
        // This file names every guarded spelling in its own tables and prose.
        if relative == guard_file {
            continue;
        }
        let Ok(text) = std::fs::read_to_string(root.join(&relative)) else {
            continue;
        };
        let count = matching_lines(&text, scan.needle);
        if count > 0 {
            found.push((relative, count));
        }
    }

    let mut expected: Vec<(String, usize)> = scan
        .allowed
        .iter()
        .map(|allowed| (allowed.path.to_string(), allowed.lines))
        .collect();
    expected.sort();
    found.sort();

    assert_eq!(
        found,
        expected,
        "\n\
         The set of non-comment lines containing `{needle}` has changed.\n\
         \n\
         {advice}\n\
         \n\
         If the new site is genuinely justified, add it to the matching table \
         in {guard_file} with the reason. The count is a number of LINES, not \
         of occurrences.\n",
        needle = scan.needle,
        advice = scan.advice,
    );
}

#[test]
fn every_direct_interfaces_read_is_justified() {
    assert_scan(&Scan {
        needle: ".interfaces",
        allowed: ALLOWED,
        advice: "`Package.interfaces` and `SourceFile::interfaces()` are not \
                 the complete set of interface bodies: a service's inline \
                 shape lives outside both. Walk \
                 `ridl_ir::v2::Package::shapes()` or \
                 `ridl_syntax::ast::SourceFile::shapes()` instead — they yield \
                 a named interface and an inline shape alike, each carrying \
                 the identity name and the owning service. A site that cannot \
                 be a `shapes()` walk produces the store, diffs two of them \
                 pairwise, or is a test fixture.",
    });
}

/// The companion scan: having taken `shapes()`, reading the raw body's `name`
/// or `visibility` back out of it.
///
/// This is not a hypothetical bypass. `shape.interface.interactions` is the
/// idiomatic access at almost every converted site, so `shape.interface.name`
/// reads as ordinary code — and it is exactly the value that is `""` for an
/// inline shape, which is what produced two of the six defects.
#[test]
fn every_read_of_an_inline_shapes_empty_fields_is_justified() {
    assert_scan(&Scan {
        needle: ".interface.name",
        allowed: ALLOWED_NAME_READS,
        advice: EMPTY_FIELD_ADVICE,
    });
    assert_scan(&Scan {
        needle: ".interface.visibility",
        allowed: ALLOWED_VISIBILITY_READS,
        advice: EMPTY_FIELD_ADVICE,
    });
}
