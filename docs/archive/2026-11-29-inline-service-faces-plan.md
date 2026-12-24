# Descriptors and Faces for a Service's Inline Shape Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use
> superpowers:subagent-driven-development (recommended) or
> superpowers:executing-plans to implement this plan task-by-task. Steps use
> checkbox (`- [ ]`) syntax for tracking.

**Goal:** For every inline `service` body, the Rust backend emits the
descriptor, the member descriptors, the size tables and the interaction face
that it emits for a named interface with the same body, named by the service's
declared name (driftsys/ridl#1485).

**Architecture:** The codegen model's `Service` gains `Spellings declared = 12`,
filled by the lowering for every service. In the Rust backend, one helper
returns the name of any interface shape (the `Spellings` an `interface`
declaration carries, or `model.services[inline_of_service].declared` for an
inline shape), and every emitter, the claim tables and the doc link resolver
read that helper. The skips on the shape's identity are then deleted, so an
inline shape goes through the same emitters as a named interface.

**Tech Stack:** Rust, prost and protox for the codegen protocol
(`crates/ridl-ir/build.rs`), `quote` and `prettyplease` in the Rust backend,
insta snapshots in `crates/ridlc/tests/corpus.rs`, `ridl-loopback` for the
behaviour test, `cargo xtask freeze` for the frozen surfaces.

**Spec:** `docs/wip/2026-11-29-inline-service-faces-design.md` (approved
2026-11-29; its decisions are final).

## Decisions this plan adds to the design

1. **Task split.** The design suggests (2) descriptors and claims, then (3) the
   face and doc links. The code does not allow that split without a new inline
   branch: `generate_pipeline_over` in `crates/ridl-backend-rust/src/lib.rs`
   (the `built` walk, lines 263-300 at f27f54bf1) calls `face::one_interface` on
   every interface whose descriptors were built, and `ctx.faced` is computed
   from the same list. Emitting descriptors for an inline shape while its face
   is still skipped would need an identity test inside that loop, which is the
   second code path the design's anti-goals forbid. So task 2 introduces the
   helper with no change of output, and task 3 deletes every skip at once.
2. **The helper.** `descriptors::shape_name(model, interface)` returns a
   `ShapeName` that carries the spellings and the kind word (`interface` or
   `service`). The design leaves this to the builder.
3. **A malformed model is refused before the per-interface walk.** In the
   pipeline, a `GenerateError` raised inside the walk turns into a skip note.
   The helper's error must refuse the whole model, so both entry points call the
   helper for every interface first, as `generate_pipeline_over` already does
   for the catalog hash.
4. **The descriptor's doc comment does not read the interface's doc fields
   today** (`one_interface_public`, `descriptors.rs:196-207`): only the face
   module does (`face.rs:505`). So "read the documentation from the `Service`"
   applies to the face module only; the descriptor keeps its generated sentence.
5. **`freeze/codegen-protocol.txt` is regenerated in task 1**, with the field
   that changes it, and the generated-crate dump in task 4, as the design
   suggests.

## Global Constraints

- `Interface::NAME` for an inline shape is the service's declared name
  (`"HvacCabin"`), not the global name.
- Names: descriptor `<Declared>`, member descriptor `<Declared><MemberCamel>`,
  face module `<declared snake>`, no-face note `__RIDL_NO_FACE_<Declared>`.
- Induced types of an inline shape keep their current names (for example
  `VehClusterHvacCabinGetBoundsParams`). No existing generated item is renamed.
- No new code path for inline shapes in an emitter: the only difference is where
  the name is read from.
- No spelling is derived inside the backend. The backend never calls
  `ridl_ir::name` on a service name (ADR-0016).
- A malformed model (no `inline_of_service`, an index out of range, an absent or
  empty `declared`) is a `GenerateError`, never a derived fallback.
- Generated doc comments and claim sources say "service `X`" for an inline shape
  where they say "interface `X`" for a named interface.
- A frozen surface gains lines and loses none (ADR-0029, `freeze/README.md`). Do
  not hand-write a dump or a snapshot; regenerate it with the command named.
- Implementers run focused tests only: `cargo test -p <crate> --locked <filter>`
  and `cargo clippy -p <crate> --all-targets --locked -- -D warnings`. CI runs
  the full gate.
- TDD: each test's red state is a failed assertion, not a compile error.
- No story id, epic name or plan name in code, rustdoc, `docs/book/`,
  `docs/design/` or `docs/technotes/`. Prose is plain literal English.
- Every `ridl` fence added to `docs/book/` is compiled by
  `crates/ridl/tests/book_examples.rs`; this plan adds none there.
- Conventional Commits with a scope from `.git-std.toml`; each commit ends with
  the attribution trailer the session gives.
- Work only in `/Users/sebastientasson/Workspace/driftsys/ridl-1485`.

## Review Focus

1. **An inline shape the face cannot carry** (`HvacCabin` in veh-cluster has a
   fallible `T | E` reply). Expected: `__RIDL_NO_FACE_HvacCabin` saying "service
   `HvacCabin`", no descriptor, the rest of the package unaffected. Tests in
   task 3 (`induced_call_refusals.rs`, the veh-cluster corpus snapshot).
2. **Two inline services, or an inline service and a named interface, whose
   snake_case agrees** (`service HTTPServer {…}` beside `interface HttpServer`).
   Expected: the claim table refuses with both sources named, one of them
   "service `HTTPServer`". Test in task 3.
3. **An inline service with only `fixed` members.** Expected: a descriptor, no
   face module, and a doc link to it renders as a code span. Test in task 3.
4. **A service in the named form** (`service Control: Cabin, Horn`). Expected:
   no new item (no `pub struct Control`), `Service.declared` still filled. Tests
   in tasks 1 and 3.
5. **A model whose inline `Service.declared` is absent** (a hand-built or
   damaged request). Expected: a `GenerateError` that names the field, no panic,
   no output. Test in task 2.

---

### Task 1: The model carries the spellings of a service's declared name

**Files:**

- Modify: `crates/ridl-ir/proto/ridl/codegen/v1/model.proto` (`message Service`,
  after `rules = 11`)
- Modify: `crates/ridl-ir/src/codegen/lower.rs` (`Lowering::services`, about
  line 1673; the `v1::Service { … }` literal)
- Test: `crates/ridl-ir/src/codegen/tests.rs`
  (`a_service_global_name_reaches_the_codegen_model`, line 5871, and a new test
  beside it)
- Regenerate: `crates/ridlc/tests/snapshots/corpus__codegen@*.snap`,
  `freeze/codegen-protocol.txt`

**Interfaces:**

- Produces: `v1::Service.declared: Option<v1::Spellings>`, `Some` for every
  lowered service, filled by
  `names::spellings(<last segment of the service's
  global name>)`. Task 2
  reads it.

- [ ] **Step 1: Add the field to the proto and a test that reads it**

Add to `message Service`, with the design's comment:

```proto
// The spellings of the service's declared name, the last segment of `name`.
Spellings declared = 12;
```

Do not fill it in the lowering yet (the struct literal in `services()` gets
`declared: None`), so the build compiles and the test below fails on its
assertion. Add to `crates/ridl-ir/src/codegen/tests.rs`:

```rust
#[test]
fn a_service_carries_the_spellings_of_its_declared_name() {
    // One inline service and one named-form service.
    let package = v2::Package {
        name: "veh.cluster".to_owned(),
        services: vec![
            v2::Service {
                name: "veh.cluster.HvacCabin".to_owned(),
                shapes: vec![v2::ServiceShape {
                    kind: Some(v2::service_shape::Kind::Inline(v2::Interface::default())),
                }],
                ..Default::default()
            },
            v2::Service {
                name: "veh.cluster.HTTPControl".to_owned(),
                shapes: vec![v2::ServiceShape {
                    kind: Some(v2::service_shape::Kind::InterfaceRef("Cabin".to_owned())),
                }],
                ..Default::default()
            },
        ],
        ..Default::default()
    };
    let model = lower(&package, &[]);
    let inline = model.services[0].declared.as_ref().expect("inline form");
    assert_eq!(inline.declared, "HvacCabin");
    assert_eq!(inline.snake, "hvac_cabin");
    assert_eq!(inline.camel, "HvacCabin");
    let named = model.services[1].declared.as_ref().expect("named form");
    assert_eq!(named.declared, "HTTPControl");
    assert_eq!(named.snake, "http_control");
    assert_eq!(named.screaming, "HTTP_CONTROL");
}
```

Also extend `doc_carrier_field_numbers` (line 3231) only if it lists every
`Service` field; it lists the doc fields only, so leave it.

- [ ] **Step 2: Run the test and see it fail**

Run:
`cargo test -p ridl-ir --locked a_service_carries_the_spellings_of_its_declared_name`
Expected: FAIL at `expect("inline form")` (the field is `None`).

- [ ] **Step 3: Fill the field in `services()`**

`declared: Some(spellings(<last segment of service.name>))`, using
`names::spellings` already imported in `lower.rs` (line 490 uses it). The last
segment is the text after the last `.`; `dotted_name(&service.name).segments`
already holds it.

- [ ] **Step 4: Run the ridl-ir tests**

Run: `cargo test -p ridl-ir --locked` Expected: PASS, including
`a_service_global_name_reaches_the_codegen_model`.

- [ ] **Step 5: Regenerate the model snapshots and the protocol dump**

Run: `INSTA_UPDATE=always cargo test -p ridlc --locked --test corpus` then
`cargo xtask freeze update`. Expected: `git diff --stat` lists only
`crates/ridlc/tests/snapshots/corpus__codegen@*.snap` (each service gains a
`declared` object, nothing else changes) and `freeze/codegen-protocol.txt` (one
added line,
`ridl.codegen.v1.Service.declared = 12 singular ridl.codegen.v1.Spellings`).
Check with `git diff -U0 freeze/codegen-protocol.txt | grep '^-[^-]'` that no
line is removed. Run `cargo test -p ridlc --locked --test corpus` again: PASS.
Run `cargo test -p ridlc-gen-model --locked` and
`cargo test -p ridlc-gen-rust --locked`: PASS (they compare in-process and
plugin output, no snapshot).

- [ ] **Step 6: Commit**

```bash
git add crates/ridl-ir crates/ridlc/tests/snapshots freeze/codegen-protocol.txt
git commit -m "feat(ridl-ir): carry the spellings of a service's declared name in the codegen model"
```

---

### Task 2: One name helper for every interface shape, no change of output

**Files:**

- Modify: `crates/ridl-backend-rust/src/descriptors.rs` (replace
  `declared_name`, lines 63-71; `interface_items`; `one_interface_public`;
  `table_doc` callers; the descriptor doc at line 196)
- Modify: `crates/ridl-backend-rust/src/face.rs` (`interface_items` line 162,
  `one_interface` line 281, `module_ident` line 1060, `interface_snake` line
  1872, and every doc string that writes "interface `{iface_name}`")
- Modify: `crates/ridl-backend-rust/src/face/{blocking,futures,serve}.rs` (the
  same doc strings)
- Modify: `crates/ridl-backend-rust/src/claims.rs` (`check`, lines 212-238;
  `face_module`; the three unit tests at lines 384-436 that call
  `face::module_ident`)
- Modify: `crates/ridl-backend-rust/src/docs.rs` (`Links::resolve`, the
  interface loop at line 200)
- Modify: `crates/ridl-backend-rust/src/lib.rs` (`generate_face_with` line 151,
  `generate_pipeline_over` line 265, `face_refused_after_linking` line 344,
  `skipped_interface_note` line 373)
- Test: `crates/ridl-backend-rust/src/descriptors.rs` (`mod tests`, line 1096)
  and `crates/ridl-backend-rust/src/tests.rs`

**Interfaces:**

- Consumes: `v1::Service.declared` (task 1).
- Produces, in `descriptors.rs`:

```rust
pub(crate) struct ShapeName<'m> {
    pub(crate) spellings: &'m v1::Spellings,
    /// `true` for a service's inline shape.
    pub(crate) service: bool,
}
impl ShapeName<'_> {
    pub(crate) fn declared(&self) -> &str;     // spellings.declared
    pub(crate) fn kind(&self) -> &'static str; // "interface" or "service"
    pub(crate) fn subject(&self) -> String;    // "interface `Cabin`" or "service `HvacCabin`"
}
pub(crate) fn shape_name<'m>(
    model: &'m v1::Model,
    interface: &'m v1::Interface,
) -> Result<ShapeName<'m>, GenerateError>;
/// Temporary: the skip condition until task 3 deletes every use of it.
pub(crate) fn is_inline_shape(interface: &v1::Interface) -> bool;
```

- Produces, in `face.rs`:
  `pub(crate) fn module_ident(model: &v1::Model, interface: &v1::Interface) -> Result<Ident, GenerateError>`
  (reads `shape_name(..)?.spellings.snake`; `interface_snake` is deleted or
  becomes a call to the helper).

- [ ] **Step 1: Write the helper's unit tests**

In `descriptors.rs` `mod tests`, build a `v1::Model` by hand with one
`v1::Service { declared: Some(spellings-like value for "HvacCabin"), .. }` and
interfaces with each identity. Tests:

```rust
#[test]
fn a_declared_interface_is_named_by_its_own_spellings() {
    // identity Declared("Cabin") -> declared() == "Cabin", kind() == "interface",
    // subject() == "interface `Cabin`"
}
#[test]
fn an_inline_shape_is_named_by_its_service() {
    // identity Service(..), inline_of_service Some(0) -> declared() == "HvacCabin",
    // spellings.snake == "hvac_cabin", kind() == "service",
    // subject() == "service `HvacCabin`"
}
#[test]
fn a_malformed_inline_shape_is_refused() {
    // four cases, each `shape_name(..)` is Err and the message contains the
    // quoted text: inline_of_service None -> "inline_of_service";
    // index 5 with one service -> "out of range"; declared None -> "declared";
    // declared Some with empty `declared` string -> "declared".
}
```

In `src/tests.rs`, add a test that calls
`crate::generate_pipeline_over(&model, &[WireEncoding::FlatBuffers], false)` on
a lowered model of a one-inline-service package (`ridlc` is not a dependency of
the unit tests; build the `v2::Package` by hand as task 1 does, with one signal)
whose `services[0].declared` is set to `None` after lowering, and asserts
`Err(e)` with `e.message.contains("declared")`. Do the same through
`generate_face_with`'s path only if a hand-built model can reach it; it takes a
`v2::Package`, so its validation is covered by reading.

- [ ] **Step 2: Run the tests and see them fail**

Write `shape_name` first with a body that returns
`Err(GenerateError { message: String::new() })`, and `ShapeName`'s methods with
their real bodies, so the tests compile. Run:
`cargo test -p ridl-backend-rust --locked --lib shape` and
`cargo test -p ridl-backend-rust --locked --lib malformed` Expected: the two
naming tests FAIL on `expect`/`assert`; the malformed tests FAIL on the message
assertion (the message is empty); the pipeline test FAILS because the pipeline
does not call the helper yet and returns `Ok`.

- [ ] **Step 3: Implement `shape_name` and route every reader through it**

- `shape_name`: `Identity::Declared(s)` gives `s`; `Identity::Service(_)` gives
  `model.services[inline_of_service].declared`; a missing identity, a missing or
  out-of-range index, or an absent or empty `declared` is a `GenerateError`
  whose message starts with `malformed codegen model:` and names the field.
- Delete `declared_name`. Each of its callers reads `shape_name(..)?`, or
  `.ok()?` in `Links::resolve`, which returns `Option`.
- Each identity skip (`descriptors::interface_items`, `face::interface_items`,
  the two filters in `lib.rs`, the loop in `claims::check`, the loop in
  `Links::resolve`) is rewritten as `is_inline_shape(interface)`. This keeps the
  output unchanged; task 3 deletes them.
- `generate_pipeline_over` and `generate_face_with` call `shape_name` for every
  `model.interfaces` entry before any other walk (beside
  `descriptors::catalog_hash(&ctx)?`), so a malformed model is refused, not
  skipped.
- Every generated doc string and claim source that writes "interface
  `{iface_name}`" writes `{subject}` instead (threaded beside `iface_name`; the
  sites are `descriptors.rs:197`, `face.rs` lines 504, 807, 879, 917, 974, 1198,
  1346, 1483, 1512, `face/blocking.rs` 118, 128, 314, 443, `face/futures.rs`
  743, `face/serve.rs` 199, 314, `claims.rs` 219, 226, 234, 279, 287, `lib.rs`
  347). `lib.rs:377-379` (" Interface `X` carries…") uses the kind word with an
  upper-case first letter. Sites that use the name as a Rust path or a constant
  (`NAME`, `table_doc`'s `<{iface_name} as Sizes<…>>`, the descriptor ident)
  keep `declared()`.
- The claims unit tests pass `&v1::Model::default()` to `module_ident`.
- `xtask/tests/shape_walk.rs` counts lines containing `.interfaces` per file. If
  a count in a `crates/ridl-backend-rust/src/*` row changes, update that row's
  `lines`; the `why` texts stay true in this task.

- [ ] **Step 4: Run the tests; the output must be unchanged**

Run: `cargo test -p ridl-backend-rust --locked`,
`cargo test -p ridlc --locked --test corpus`,
`cargo test -p xtask --locked --test shape_walk`,
`cargo clippy -p ridl-backend-rust --all-targets --locked -- -D warnings`.
Expected: PASS with no snapshot change and no change to
`crates/ridl-backend-rust/tests/generated/*.rs`
(`cargo test -p ridl-backend-rust --locked --test interaction_face_regeneration`
passes without `RIDL_UPDATE_GENERATED`). `git status` shows no snapshot file.

- [ ] **Step 5: Commit**

```bash
git add crates/ridl-backend-rust xtask/tests/shape_walk.rs
git commit -m "refactor(ridl-backend-rust): read the name of every interface shape through one helper"
```

---

### Task 3: Emit descriptors, claims and a face for an inline shape

**Files:**

- Modify: `crates/ridl-backend-rust/src/{descriptors,face,claims,docs,lib}.rs`
  (delete `is_inline_shape` and each use; update the rustdoc of
  `descriptors::interface_items` lines 45-52 and `face::interface_items` lines
  157-161, which say the inline shape is skipped)
- Modify: `crates/ridl-backend-rust/src/docs.rs` (add
  `DocParts::service(service: &v1::Service)`; doc links for an inline shape)
- Modify: `crates/ridl-backend-rust/src/face.rs:505` (the module doc reads the
  service's `DocParts` for an inline shape)
- Modify: `xtask/tests/shape_walk.rs` (the `why` texts of the
  `ridl-backend-rust` rows at lines 98-137 say the inline shape is skipped;
  rewrite them to say it is walked like a named interface)
- Test: `crates/ridl-backend-rust/tests/descriptor_generation.rs`,
  `tests/name_collision_claims.rs`, `tests/generated_docs.rs`,
  `tests/induced_call_refusals.rs`
- Regenerate: `crates/ridlc/tests/snapshots/corpus__rust@*.snap`

**Interfaces:**

- Consumes: `descriptors::shape_name`, `ShapeName::{declared, kind, subject}`,
  `face::module_ident(model, interface)` (task 2).
- Produces: `docs::DocParts::service(&v1::Service) -> DocParts`, and a helper
  `docs::shape_doc_parts<'m>(model: &'m v1::Model, interface: &'m v1::Interface) -> DocParts<'m>`
  that returns the service's parts for an inline shape and `DocParts::interface`
  otherwise. Task 4 relies on the emitted names `<Declared>`,
  `<Declared><Member>`, `<snake>::{Client, Publisher, serve, Provider}`.

- [ ] **Step 1: Write the failing tests**

Each test uses an inline ridl source compiled with `ridlc::compile` and
`generate_pipeline(.., &[WireEncoding::FlatBuffers], false, &[])` (the helpers
in each file already do this: `refusal` in `name_collision_claims.rs`,
`pipeline_source` in `generated_docs.rs`).

In `descriptor_generation.rs`:

```rust
#[test]
fn an_inline_service_gets_the_items_of_a_named_interface() {
    // package probe.inline; type Level : integer [0..100];
    // /// A cabin panel.
    // service Panel { signal level : Level @10ms  command setLevel(level: Level) }
    // assert the source contains: "pub struct Panel;",
    // "impl ::ridl_rt::contract::Interface for Panel", the NAME line with "\"Panel\""
    // (compare whitespace-free with `dense`), "pub struct PanelLevel;",
    // "pub struct PanelSetLevel;", "pub mod panel", "service `Panel`",
    // and "A cabin panel." inside the module doc; and it does not contain
    // "\"probe.inline.Panel\"" as NAME.
}
#[test]
fn a_named_form_service_gets_no_item() {
    // interface Cabin { signal level : Level @10ms } service Control : Cabin
    // assert !source.contains("pub struct Control") and !source.contains("pub mod control")
}
#[test]
fn an_inline_service_with_only_fixed_members_has_a_descriptor_and_no_face() {
    // service Info { fixed version : Level = 1 } (use the fixed syntax the
    // fixtures already use); assert "pub struct Info;" and no "pub mod info"
}
```

In `name_collision_claims.rs`, with `refusal` and `names_all`:

```rust
#[test]
fn a_member_descriptor_of_an_inline_service_named_like_a_declaration_is_refused() {
    // type PanelTemperature : integer [-40..85]
    // service Panel { signal temperature : PanelTemperature @10ms }
    // names_all: "`PanelTemperature`", "declaration `PanelTemperature`",
    // "member `temperature`", "service `Panel`"
}
#[test]
fn an_inline_service_and_an_interface_equal_under_snake_case_are_refused() {
    // interface HttpServer { signal level : Level @10ms }
    // service HTTPServer { signal level : Level @10ms }
    // names_all: "`http_server`", "interface `HttpServer`", "service `HTTPServer`"
}
```

In `generated_docs.rs`, with `pipeline_source`:

```rust
#[test]
fn a_link_to_an_inline_service_member_resolves_to_its_face() {
    // package veh.svc; type Level ...; service Panel { signal level : Level @10ms
    //   command setLevel(level: Level) }
    // /// See [Panel.level] and [Panel]. on a type declared in the same file
    // assert source contains "[Panel.level](crate::veh::svc::panel::Client::level)"
    // and "[Panel](crate::veh::svc::panel)"
}
```

In `induced_call_refusals.rs`, rename
`an_unbounded_induced_request_of_a_service_shape_refuses_nothing` to
`an_unbounded_induced_request_of_a_service_shape_is_refused_like_an_interface`;
update its rustdoc (lines 282-286) and assert, for each encoding list:
`source.contains("__RIDL_NO_FACE_Pump")`, `source.contains("Service`Pump`")`,
`!source.contains("pub struct Pump;")`, and (unchanged)
`source.contains("pub mod healthy")`. Leave
`a_bounded_induced_request_of_a_service_shape_is_a_root` unchanged.

- [ ] **Step 2: Run them and see them fail**

Run:
`cargo test -p ridl-backend-rust --locked --test descriptor_generation inline`,
`... --test name_collision_claims inline`,
`... --test generated_docs inline_service`,
`... --test induced_call_refusals service_shape` Expected: each new or changed
test FAILS on a `contains` assertion (the items are absent, the pipeline returns
`Ok` where a refusal is expected, the note is absent). `a_named_form_service…`
passes already; it guards against an item for the named form.

- [ ] **Step 3: Delete the skips and read the service's documentation**

Delete `is_inline_shape` and its five uses. In `face::one_interface`, build the
module doc from `docs::shape_doc_parts(ctx.model, interface)`. In
`Links::resolve`, the interface loop matches `"{package}.{declared}"` for every
shape through `shape_name(..).ok()?`; nothing else in it changes.

- [ ] **Step 4: Run the focused tests**

Run: `cargo test -p ridl-backend-rust --locked`. Expected: PASS. The regenerated
checked-in faces under `tests/generated/` do not change (their fixtures declare
no inline service; check with the regeneration test).

- [ ] **Step 5: Regenerate the corpus snapshots and check the diff**

Run: `INSTA_UPDATE=always cargo test -p ridlc --locked --test corpus`. Expected:
`corpus__rust@veh-cluster.snap` gains the items of `Wheels` and
`__RIDL_NO_FACE_HvacCabin` (or the `HvacCabin` items, whichever the face
decides), `corpus__rust@services-workspace.snap` gains the items of `Mirrors`,
and any other `corpus__rust@*` snapshot whose entry has an inline service gains
its items. Check `git diff -U0 crates/ridlc/tests/snapshots | grep '^-[^-]'`
prints no line. Run the corpus test again without the variable: PASS. Then
`cargo test -p xtask --locked --test shape_walk` (after the `why` edits) and
`cargo test -p ridlc-gen-rust --locked`: PASS.
`cargo clippy -p ridl-backend-rust --all-targets --locked -- -D warnings`: PASS.

- [ ] **Step 6: Commit (the breaking commit)**

```bash
git add crates/ridl-backend-rust crates/ridlc/tests/snapshots xtask/tests/shape_walk.rs
git commit -F - <<'EOF'
feat(ridl-backend-rust)!: emit descriptors and a face for a service's inline shape

An inline service body now gets the descriptor, the member descriptors,
the size tables and the face of a named interface with the same body,
named by the service's declared name. The claim tables claim these items.

BREAKING CHANGE: for an inline service `S`, the package must not declare
an item named `S<Member>` for a member of `S` (compared in CamelCase),
and no named interface of the package may have the snake_case spelling of
`S`. For example, `service HvacCabin { signal temperature … }` beside
`type HvacCabinTemperature` is now refused at `ridl build`, with both
sources named.
EOF
```

---

### Task 4: Behaviour over ridl-loopback, freeze dump and records

**Files:**

- Modify: `crates/ridl-backend-rust/tests/fixtures/interaction_face.ridl` (add
  one inline service)
- Regenerate: `crates/ridl-backend-rust/tests/generated/interaction_face.rs`
- Test: `crates/ridl-backend-rust/tests/interaction_face.rs`
- Regenerate: `freeze/generated/veh-cluster/` (`cargo xtask freeze update`)
- Modify: `docs/design/interaction-face.md` ("The descriptors", lines 56-60;
  leave the superseded rule 5 near line 1230 as written)
- Modify: `docs/book/generated-code.md` ("What the crate contains" or "The
  face": one paragraph, see step 6)
- Modify: `docs/design/catalog-descriptor.md` (delete lines 604-606, the
  paragraph that says the Rust backend emits nothing for an inline shape)
- Modify: `docs/design/codegen-plugins.md` (the "Documentation fields" paragraph
  near line 179, or the paragraph that first lists the model's messages: one
  sentence on `Service.declared`)
- Modify: `docs/technotes/rust-backend-name-collisions.md` ("The claim tables",
  lines 113-128)

**Interfaces:**

- Consumes: the emitted names of task 3, for an inline service `Panel` in
  package `face.demo`: `generated::Panel`,
  `generated::panel::{Client,
  Publisher, serve, Provider}`.

- [ ] **Step 1: Add the inline service to the fixture and see the guard fail**

Append to `interaction_face.ridl`, using the types the fixture already declares
(`Level`, `Window`, `Average`, `Warning`) and a name no declaration has:

```ridl,ignore
/// A panel declared as an inline service.
service Panel {
  signal level : Level @10ms
  event tripped : Warning @[100ms..1s]
  command setLevel(level: Level)
  query average(window: Window): Average
}
```

Run:
`cargo test -p ridl-backend-rust --locked --test interaction_face_regeneration`
Expected: FAIL on the byte comparison (the checked-in face lacks `Panel`). Then
run it with `RIDL_UPDATE_GENERATED=1` to rewrite
`tests/generated/interaction_face.rs`, and run it again without: PASS.

- [ ] **Step 2: Write the round trips**

In `interaction_face.rs`, after the `Cabin` round trips, one test per kind,
modelled on `round_trip_signal_publish_and_read`,
`round_trip_event_raise_and_receive`, `round_trip_command_is_acknowledged` and
`round_trip_query_reply_is_delivered`, over `generated::panel` and a
`PanelProvider` that implements `generated::panel::Provider`:

- `inline_service_signal_publish_and_read`: publish 21, read 21 with
  `Provenance::Live`.
- `inline_service_event_raise_and_receive`: the raised value is received once.
- `inline_service_command_is_acknowledged`: `Poll::Ready(Ok(()))` and the
  provider recorded `[42]`.
- `inline_service_query_reply_is_delivered`: reply
  `generated::Average::new_unchecked(7)`.
- `inline_service_descriptor_names_the_service`:
  `<generated::Panel as Interface>::NAME == "Panel"` and its `CATALOG` equals
  `CATALOG`.

Their red state is step 1's guard failure: before step 1 the items do not exist.
To confirm the tests read the generated face, comment out the body of the signal
publication in the generated `panel::Publisher` locally, see
`inline_service_signal_publish_and_read` FAIL on its assertion, and restore the
file (`git diff --exit-code tests/generated/` after).

- [ ] **Step 3: Run the behaviour tests**

Run: `cargo test -p ridl-backend-rust --locked --test interaction_face`.
Expected: PASS, every existing test included.

- [ ] **Step 4: Regenerate the frozen generated crate**

Run: `cargo xtask freeze update`. Expected: `git diff --stat freeze/` lists only
`freeze/generated/veh-cluster/veh.cluster.rs`, and
`git diff -U0 freeze/ | grep '^-[^-]'` prints no line. `freeze/generated/cabin`
does not change.

- [ ] **Step 5: Update the design records**

- `interaction-face.md`, "The descriptors": remove the parenthesis that says the
  inline shape is skipped. State: an inline service body gets the same items,
  named by the service's declared name (`HvacCabin`, `HvacCabinCabinTemp`,
  `hvac_cabin`); `NAME` is the declared name; the face module's documentation is
  read from the `Service`, because the inline `Interface` carries none.
- `catalog-descriptor.md`: delete the paragraph at lines 604-606.
- `codegen-plugins.md`: `Service.declared` (field 12) holds the spellings of the
  service's declared name, for the inline and the named form; an inline shape's
  `Interface.identity` stays the global name, and a plugin reaches the spellings
  through `Interface.inline_of_service`.
- `rust-backend-name-collisions.md`, "The claim tables": an inline shape claims
  its descriptor (type and value), each member descriptor and its face module,
  with sources that say "service `S`". Replace the last sentence ("so the tables
  reject no package that built") with the fact that the claims of an inline
  shape can refuse a package that built before this change, with the refused
  pair as the example.
- Check, without editing unless false: `docs/design/deployment-descriptor.md`
  and the RSDL-808 text. On `main` at f27f54bf1 neither mentions "no generated
  Rust type" (that text is on the attach branch), so nothing changes here.

- [ ] **Step 6: Update the book**

`docs/book/generated-code.md`: on `main` it has no list of interfaces without a
generated Rust type and no advice about the attach table (both are on the attach
branch). Add one paragraph under "The face" instead: a `service` with an inline
body gets the same descriptor and face as an `interface` with that body, named
by the service's name (`service Panel { … }` gives `Panel` and the module
`panel`); a service that lists interfaces (`service Control: Cabin, Horn`) adds
no item. Use prose and inline code only, no `ridl` fence.

- [ ] **Step 7: Run the doc checks that need no full build**

Run: `prim fmt` on each edited Markdown file, then `just link-check`,
`just doc-path-check` and `just story-id-check`. Expected: PASS.

- [ ] **Step 8: Commit**

```bash
git add crates/ridl-backend-rust/tests freeze/generated docs/design docs/book docs/technotes
git commit -m "test(ridl-backend-rust): round-trip an inline service over ridl-loopback and record the inline faces"
```

- [ ] **Step 9: The driver runs, once, before opening the pull request**

`just freeze-check`, `just book-check`, `just link-check`,
`just doc-path-check`, `just story-id-check`, `just demo`, and
`cargo test -p xtask --locked --test shape_walk`. All must pass. The pull
request title is the breaking commit's subject with the `!`, and its body
carries the `BREAKING CHANGE:` paragraph, because the merge is a squash.

---

### Task 5: Owner's build check (the owner's task, not an implementer's)

- [ ] The driver opens the pull request and does not merge it.
- [ ] The owner runs `ridl build` from the branch on their own systems and
      reports the result. Any claim refusal names both sources; each one is a
      pair the breaking change describes.
- [ ] The owner also counts the `__RIDL_NO_FACE_<Service>` constants the build
      leaves for inline services. Each one is an inline service the face cannot
      carry, for the reason its doc comment states, and a component that uses
      one still gets no attach table. In the corpora of this repository, two
      inline services out of the ones present (`HvacCabin`, `Mirrors`) are in
      that case. The count decides whether the attach design needs a partial
      attach table before its first pull request.
- [ ] The pull request merges only after that report.

## Steps for the driver, outside the tasks

- After the design's approval (already given), file the TypeScript backend gap
  as an issue: `crates/ridl-backend-ts/src/codec.rs` skips inline shapes, so an
  inline service gets no `XClient` class. Link it from the pull request body.
  Not an implementer step.

## Hand-off

The branch `feat/component-attach` (worktree `../ridl-component-attach`) rebases
onto this change after it merges and removes its inline condition in
`crates/ridl-backend-rust/src/instances.rs` (`path_of` returning `None` for an
inline key).
