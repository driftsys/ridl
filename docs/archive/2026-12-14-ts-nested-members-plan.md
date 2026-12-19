# Nested members in the TypeScript output Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use
> superpowers:subagent-driven-development (recommended) or
> superpowers:executing-plans to implement this plan task-by-task. Steps use
> checkbox (`- [ ]`) syntax for tracking.

**Goal:** `ridl build --emit typescript` and `--emit flatbuffers` accept a unit
that holds a nested interface member, and the generated TypeScript client
reaches each instance through a view of the nested interface's client class
(driftsys/ridl#1522, driftsys/ridl#1524).

**Architecture:** Every generated client class holds its interface number in a
private `#iface` field and every port call reads it. An outer class builds one
view per instance in its constructor, through a module-private factory of the
nested class, and returns it from an accessor. The instance numbers are in the
outer member table. `bind` registers each nested signal check under each
instance number, and the outer `onEvent` wraps each view's events in a variant
of `<Outer>Event`. `ridlc` stops refusing the two emits with RIDL-167 and raises
RIDL-168 for a `typescript` build at a stream member or an upload of a nested
interface, and at a nested member whose interface another package declares.

**Tech Stack:** Rust (`ridlc`, `ridl-backend-ts`, `ridl-backend-flatbuffers`,
`ridl-backend-rust` tests, the `ridl` CLI tests), insta snapshots, Deno tests
over `@driftsys/ridl-runtime`'s `FakePort`, `just` recipes.

**Spec:** `docs/wip/2026-12-14-ts-nested-members-design.md`

## Global Constraints

- The TypeScript output stays consumer-side: no publisher, no provider.
- No change to `packages/ridl-runtime` or `packages/ridl-transport-ws`, and no
  change to the wasm module the Rust backend writes.
- `just freeze-check` passes with every row of `freeze/surfaces.toml` in place.
  If it reports a break, stop and report; do not remove a row.
- A client class that is not nested and does not nest changes only by the
  private `#iface` field and its reads. Read every snapshot diff of an existing
  module and keep only those changes.
- Shipped docs, rustdoc and generated comments name no story ids; plain literal
  English (AGENTS.md).
- Commit messages: Conventional Commits with a scope from `.git-std.toml`,
  ending with `Co-Authored-By: Claude Opus 5.5 <noreply@anthropic.com>`. Never
  `git stash`.
- Run focused crate tests locally with `--no-fail-fast`; CI runs the full gate.
  Before the last push, run `cargo test --workspace --no-fail-fast` (the xtask
  and plugin crates included) and `just cabin-ws-demo`.

## Review Focus

1. **A view's port calls.** Every method of a view — call, query, subscribe,
   held sample, read, watch, `onEvent` — reaches the port under the instance
   number, never under the nested interface's own number or the outer number.
   Pinned by the "no `<Interface>.<member>.iface` in a method body" test in Task
   2 and by the Deno test of Task 4.
2. **Indexes at the edge.** `slots(count)`, `slots(-1)`, `slots(1.5)` and
   `slots(NaN)` return `undefined`; `slots(0)` and `slots(count - 1)` return the
   views of the first and the last instance, whose numbers are not contiguous or
   ordered by index in the fixture's lock. Deno test in Task 4.
3. **Checks and events per instance.** `bind` registers each nested signal under
   each instance number exactly once and the own signals under the outer number;
   the outer `onEvent` removal removes every listener it added, own and nested;
   an instance event carries the right index. Deno test in Task 4.
4. **Shapes the emitter must not mishandle.** An outer interface with nested
   members only (gets a class); a nested interface with `fixed` members only (no
   accessor, a comment); a nested interface with signals only (no `onEvent`, no
   event variant); a nested interface in another package (RIDL-168 in `ridlc`,
   `GenerateError` in the emitter). Rust tests in Tasks 3 and 4.
5. **Refusals and acceptances by emit.** `typescript` and `flatbuffers` accept
   the `unit` fixture; `proto`, `podbuf`, `codegen-request`, `deployment` and
   plugins still draw RIDL-167; RIDL-168 for `typescript` matches the `rust`
   diagnostics on the `streamed` fixture; a mixed build with a refused emit
   still writes nothing. CLI tests in Tasks 1 and 4.

---

### Task 1: the FlatBuffers output accepts nested members

**Files:**

- Modify: `crates/ridlc/src/lib.rs` (`Emit::accepts_nested_members` near line
  854 and its rustdoc)
- Modify: `crates/ridlc/src/design_lints/nested.rs` (module docs: which emits
  generate a nested member)
- Modify: `crates/ridl-backend-flatbuffers/src/lib.rs` (the comment "The build
  refuses a unit that holds one" in `emit_identity_tables`)
- Test: `crates/ridl/tests/nested_refusal.rs`,
  `crates/ridl-backend-flatbuffers/src/tests.rs`

**Interfaces:**

- Produces: `Emit::Flatbuffers.accepts_nested_members() == true`. The `.fbs` of
  a package with a nested member: the nested interface's tables, and an
  `<Interface>Ordinal` enum of the outer interface with no entry for the nested
  ordinal.

- [ ] **Step 1: Write the failing tests.**
  - In `nested_refusal.rs`: remove `"flatbuffers"` from `REFUSED`; add
    `build_writes_flatbuffers_for_a_nested_unit`: a build of `fixture("unit")`
    with `--emit flatbuffers` exits 0 and writes `app.fbs`, which holds
    `enum ScreenOrdinal` and no `SLOTS` entry in it.
  - In `crates/ridl-backend-flatbuffers/src/tests.rs`: a package source with
    `interface Widget { signal level: Level @10ms }` and
    `interface Screen { signal a: Level @10ms  slots : [Widget; 2]  signal b: Level @10ms }`
    generates an identity enum `ScreenOrdinal` with `A = 0` and `B = 2` and no
    third entry (use the file's existing compile helper).
- [ ] **Step 2: Run**
      `cargo test -p ridl-cli --test nested_refusal --no-fail-fast` and
      `cargo test -p ridl-backend-flatbuffers --no-fail-fast`. Expected: the CLI
      test fails with RIDL-167; the backend test passes already (the skip
      exists), which pins it.
- [ ] **Step 3: Implement** the one-line change in `accepts_nested_members`, the
      rustdoc ("the FlatBuffers emit writes the nested interface's tables; a
      nested member has no entry in the identity enum"), the module docs of
      `design_lints/nested.rs`, and the comment in `emit_identity_tables` ("A
      nested member is no interaction: its ordinal is a gap in the enum").
- [ ] **Step 4: Run** the two commands of Step 2 and
      `cargo test -p ridlc --no-fail-fast`. Expected: PASS.
- [ ] **Step 5: Commit**
      `feat(ridlc): accept nested interface members in the FlatBuffers output`
      with `Closes #1524` in the body.

### Task 2: every client class holds its interface number

**Files:**

- Modify: `crates/ridl-backend-ts/src/codec.rs` (`emit_client` near 2984: the
  `#iface` field, the constructor parameter, `bind`; the call methods near 3186;
  `emit_stream_method` near 2746 and 2781; `emit_feed_methods` near 3328;
  `onEvent` near 3279; the check registration near 3274; the module docs)
- Test: `crates/ridl-backend-ts/tests/codec.rs`; snapshots under
  `crates/ridl-backend-ts/tests/snapshots/` (`codec__cabin`, `codec__common`,
  `codec__open`, `codec__streams`, `codec__strict`)

**Interfaces:**

- Produces: every `<Interface>Client` has `readonly #iface: number`, a private
  constructor `(port, codec, iface: number)`, and `bind` passes
  `<Interface>.iface`. Every port call passes `this.#iface`; the check
  registration in `bind` passes `client.#iface`. Task 3 relies on the
  constructor's third parameter.

- [ ] **Step 1: Write the failing test**
      `client_methods_address_the_port_with_the_held_interface_number` in
      `tests/codec.rs`: for the cabin module, the fixture modules the file
      already builds, and the streams fixture, take the text of each class body
      after the constructor and assert that it contains no `.iface,` read of a
      member table (`<Interface>.<member>.iface` or `entry.iface`) and that each
      `this.#port.` call's first argument is `this.#iface`; assert that each
      class declares `readonly #iface: number;`.
- [ ] **Step 2: Run**
      `cargo test -p ridl-backend-ts --test codec --no-fail-fast`. Expected: the
      new test fails.
- [ ] **Step 3: Implement** the field, the constructor parameter, `bind`, and
      every read listed under Files. Update the module docs: "a client holds its
      interface number, which `bind` sets to the interface's own number".
- [ ] **Step 4: Accept the snapshots**
      (`cargo insta test --accept -p ridl-backend-ts`); read every diff and keep
      only the field, the constructor and the `this.#iface` reads.
- [ ] **Step 5: Run** `cargo test -p ridl-backend-ts --no-fail-fast` and
      `just cabin-ws-demo` (it runs `_codec-ts-check`, which lints, checks and
      tests every fixture module with Deno). Expected: PASS, with no Deno test
      changed.
- [ ] **Step 6: Commit**
      `refactor(ridl-backend-ts): hold the interface number in each client`.

### Task 3: the codec module generates nested members

**Files:**

- Modify: `crates/ridl-backend-ts/src/codec.rs` (`Codec::new` discovery of
  `Occupant::Nested` slots; `check_names`; `emit_interface`, the member table
  entry; `emit_client`: the class condition, the port type, the views, the
  accessors, the count constant, the factory, `bind`, `<Outer>Event`, `onEvent`;
  `emit_signal_checks`; the module docs)
- Create: `crates/ridl-backend-ts/tests/fixtures/codec-nested/` (`ridl.toml`
  with `[backend.rust] encodings = ["flatbuffers"]` and
  `[backend.typescript] codec = true`, `deno.json` copied from `codec-single`,
  `screen.ridl`)
- Test: `crates/ridl-backend-ts/tests/codec.rs`, new snapshot
  `crates/ridl-backend-ts/tests/snapshots/codec__nested.snap`;
  `crates/ridl-backend-rust/tests/nested_face.rs` (the wasm test)

**Interfaces:**

- Consumes: the `(port, codec, iface)` constructor of Task 2; the codegen
  model's `NestedSlot` (`name`, `target.reference`, `target.package`,
  `target.name`, `count`, `instances[].number`).
- Produces, for the fixture of the design (section "The design"):
  - the member table entry
    `<member>: { ord: <n>, kind: "nested", instances: [<numbers in index order>] }`;
  - `let new<Interface>ClientView` and the `static { }` block in each class that
    a same-package interface nests;
  - on the outer class: `#<member>` fields,
    `static readonly <SCREAMING> = <count>` for the indexed form,
    `<member>(index: number): <Nested>Client | undefined` and
    `<member>(): <Nested>Client`;
  - in `bind`: one `checkWith` per nested signal per instance number;
  - `<Outer>Event` variants
    `{ event: "<member>"; index: number; inner: <Nested>Event }` and
    `{ event: "<member>"; inner: <Nested>Event }`, and the outer `onEvent` that
    combines the own listener and each view's `onEvent`;
  - `signalChecks(codec)` with one entry per instance per nested signal;
  - a `GenerateError` for a nested target whose `target.package` is not the
    model's package.

- [ ] **Step 1: Write the fixture** `screen.ridl`: package `nested.demo`;
      `type Level : integer [0..100]`; `struct Pair` (two `Level` fields);
      `interface Widget` with `signal level : Level @10ms`,
      `event moved : Pair @[100ms..1s]`,
      `command setLevel(level: Level) @[..50ms]`,
      `query read(at: Level): Pair @[..200ms]`; `interface Gauge` with
      `signal value : Level @10ms` only; `interface Plate` with
      `fixed id : Level` only; `interface Screen` with
      `signal brightness : Level @10ms`, `event dimmed : Level @[100ms..1s]`,
      `slots : [Widget; 3]`, `slot0 : Widget`, `gauge : Gauge`, `plate : Plate`;
      `interface Rack` with `rearSlots : [Widget; 2]` only. Run `ridl lock` on
      it so the fixture carries `interfaces.lock`; then edit the source to raise
      `slots` to `[Widget; 4]` and lock again, so the numbers of `slots` are not
      contiguous (Review Focus 2).
- [ ] **Step 2: Write the failing Rust tests** in `tests/codec.rs`, over the
      fixture's model (compile it with `ridlc::compile_workspace` as
      `cabin_model` does):
  - `the_nested_codec_module`: `insta::assert_snapshot!("nested", ...)`.
  - `a_nested_entry_lists_the_instance_numbers_of_the_model`: for `slots`,
    `slot0` and `rearSlots`, the generated `instances: [...]` equals the model's
    `NestedInstanceSlot.number`s in index order.
  - `an_interface_with_nested_members_only_has_a_client`: `RackClient` exists
    with `static readonly REAR_SLOTS = 2` and `rearSlots(index: number)`.
  - `a_fixed_only_nested_interface_has_no_accessor`: no `plate(` method; the
    comment `// plate has no accessor: interface Plate has no client class`.
  - `a_signal_only_nested_interface_adds_no_event_variant`: `ScreenEvent` has no
    `"gauge"` variant; `ScreenClient` has `gauge(): GaugeClient`.
  - `bind_registers_each_nested_signal_under_each_instance`: the `bind` text
    iterates the instances of `slots` and `slot0` for `Widget.level` and of
    `gauge` for `Gauge.value`.
  - Refusals, each with a hand-built source: two indexed members whose
    upper-cased snake case spellings are equal (`slotA` and `slot_a`; if the
    checker already refuses that pair, drop this case and say so in the task
    report); a nested member named like the `subscribeX` of another member; a
    declaration named `newWidgetClientView`; a model whose
    `NestedTarget.package` differs from the package (edit the lowered model in
    the test).
  - In `crates/ridl-backend-rust/tests/nested_face.rs`:
    `the_wasm_module_lists_the_nested_interface_payload_types`:
    `generate_wasm_module` over the nested corpus models lists
    `lint.nested.Level` and `lint.nested.Pair` in `WASM_PAYLOAD_TYPES` (design
    section 8).
- [ ] **Step 3: Run**
      `cargo test -p ridl-backend-ts --test codec --no-fail-fast` and
      `cargo test -p ridl-backend-rust --test nested_face --no-fail-fast`.
      Expected: the TypeScript tests fail (no nested output); the wasm test
      passes, which pins the claim.
- [ ] **Step 4: Implement** in `codec.rs`, in this order: discovery of the
      nested slots of each declared, non-internal interface (target, count,
      numbers; the other-package refusal); the member table entry; the name
      registrations in `check_names` and the class-level collision checks; the
      factory and its declaration before the first class; the outer class
      condition and port type; the fields, the constructor lines, the count
      constant and the accessors; `bind`; `<Outer>Event` and `onEvent`;
      `signalChecks`. Update the module docs with each rule.
- [ ] **Step 5: Accept** the new snapshot
      (`cargo insta test --accept -p ridl-backend-ts`) after reading it whole;
      no existing snapshot changes in this task.
- [ ] **Step 6: Run** `cargo test -p ridl-backend-ts --no-fail-fast`. Expected:
      PASS.
- [ ] **Step 7: Commit**
      `feat(ridl-backend-ts): generate nested interface members in the codec module`.

### Task 4: `ridlc` accepts `typescript`; RIDL-168; the Deno test

**Files:**

- Modify: `crates/ridlc/src/lib.rs` (`accepts_nested_members`; the RIDL-168 gate
  near line 1771), `crates/ridlc/src/design_lints/nested.rs` (new
  `nested_package_refusals`; module docs), `crates/ridlc/src/design_lints.rs` or
  its `mod.rs` (the re-export, wherever `nested_stream_refusals` is re-exported)
- Create: `crates/ridl/tests/fixtures/nested-members/other-package/`
  (`ridl.toml`, `screen.ridl` in package `app`, `parts/widget.ridl` in package
  `app.parts`, with `Screen { slots : [app.parts.Widget; 2] }`; model it on the
  `skipped` fixture without the untranslatable clause)
- Create: `crates/ridl-backend-ts/tests/fixtures/codec-nested/nested_test.ts`
- Modify: `justfile` (`_codec-ts-check`: a seventh fixture block for
  `codec-nested`, after the sixth, in the form of the `codec-open` block)
- Test: `crates/ridl/tests/nested_refusal.rs`

**Interfaces:**

- Consumes: Task 3's generated module; Task 1's FlatBuffers acceptance.
- Produces: `Emit::TypeScript.accepts_nested_members() == true`;
  `design_lints::nested_package_refusals(packages, sites) -> Vec<Diagnostic>`,
  one RIDL-168 per nested member whose target package differs from the member's
  package, at the member.

- [ ] **Step 1: Write the failing CLI tests** in `nested_refusal.rs`:
  - remove `"typescript"` from `REFUSED`;
  - `build_writes_typescript_for_a_nested_unit`: `fixture("unit")` with
    `--emit typescript` exits 0 (the fixture has no `codec` option, so only the
    domain module is written; also run with a copy whose manifest adds
    `[backend.typescript] codec = true` and
    `--emit typescript --emit
    flatbuffers`, and assert `app.codec.ts` holds
    `kind: "nested"`);
  - `ridl_168_refuses_each_stream_member_of_a_nested_interface_for_typescript`:
    the assertions of the `rust` test, with `--emit typescript`;
  - `ridl_168_refuses_a_nested_interface_of_another_package_for_typescript`: the
    `other-package` fixture with `--emit typescript` exits 1, one RIDL-168 that
    names `Screen.slots` and `app.parts.Widget`, at `screen.ridl`'s member line,
    and the out dir holds nothing; the same fixture with `--emit rust` exits 0.
- [ ] **Step 2: Run**
      `cargo test -p ridl-cli --test nested_refusal --no-fail-fast`. Expected:
      the new tests fail.
- [ ] **Step 3: Implement** the acceptance, the RIDL-168 gate
      (`emits.contains(&Emit::Rust) || emits.contains(&Emit::TypeScript)` for
      `nested_stream_refusals`; `nested_skip_refusals` only for `Emit::Rust`;
      `nested_package_refusals` only for `Emit::TypeScript`), and the rustdoc of
      `accepts_nested_members`. File the follow-up issue for a nested target in
      another package (`gh issue create`), and put its number in the message.
- [ ] **Step 4: Run**
      `cargo test -p ridl-cli --test nested_refusal --no-fail-fast` and
      `cargo test -p ridlc --no-fail-fast`. Expected: PASS.
- [ ] **Step 5: Write the Deno test** `nested_test.ts`, in the style of
      `codec/client_test.ts` (`FakePort` from
      `@ridl-runtime-test/tests/fake_port.ts`, a scripted codec), with one
      `Deno.test` per Review Focus item 1-3 case listed in the design's "Tests"
      section, Deno part. Add the fixture block to `_codec-ts-check`:
      `ridl build ... --emit typescript --emit flatbuffers`, `flatc`, the
      `deno.json` rewrite, `deno lint`, `deno check`, `deno test`.
- [ ] **Step 6: Run** `just cabin-ws-demo` and `just ts-check`. Expected: PASS.
      If `deno lint` refuses the factory form (`prefer-const` or another rule),
      change the form in Task 3's emitter, re-accept the snapshot, and record
      the form in the design's D-36 text in Task 5.
- [ ] **Step 7: Run** `just freeze-check`. Expected: PASS with no dump change.
- [ ] **Step 8: Commit**
      `feat(ridlc): accept nested interface members in the TypeScript output`
      with `Closes #1522` in the body.

### Task 5: documents

**Files:**

- Modify: `docs/decisions/ADR-0038-nested-members-rust-face.md` (a dated
  amendment at the end of `## Status`; amendment paragraphs under decisions 1
  and 10; a row in "Documents amended" only if the amendment changes a document
  the table does not list)
- Modify: `docs/decisions/ADR-0037-nested-interface-members.md` (the emit lists
  in the 2026-12-10 amendment paragraphs of `## Status` and decision 7: add a
  2026-12-14 sentence, do not rewrite the dated text)
- Modify: `docs/decisions/README.md` (the ADR-0038 entry)
- Modify: `docs/specification/ridl-family-overview.md` (§2 inventory row of
  ADR-0038, ledger row 47)
- Modify: `docs/specification/ridl-language-reference.md` (§14.1 "Generated for
  Rust and the catalog" bullet; §16.4 rows RIDL-167 and RIDL-168)
- Modify: `docs/book/nested-members.md` ("What is generated": the accepted
  emits, a TypeScript part with a short sketch in a `ts` fence; the book harness
  compiles only `ridl`, `typl` and `rsdl` fences)
- Modify: `docs/book/generated-code.md` ("TypeScript": a class for an interface
  with nested members only; the accessors), `docs/book/cli-reference.md`
  (RIDL-168 for a `typescript` build)
- Modify: `docs/design/ts-codec-table.md` (D-30, D-31, D-34, D-35; a new D-36;
  "Known gaps"), `docs/design/flatbuffers-codec.md` (the identity enum and a
  nested member)
- Modify: `docs/ROADMAP.md` (E2.14 row and the paragraph near line 1176)

**Interfaces:**

- Consumes: the behaviour of Tasks 1-4.

- [ ] **Step 1:** Write each change as the as-built rule. Amendment heading in
      ADR-0038: "Amended 2026-12-14 (driftsys/ridl#1522, driftsys/ridl#1524)":
      `typescript` and `flatbuffers` accept the member; the TypeScript client
      holds its number by value; the views, the count constant, the events and
      the checks per instance; RIDL-168 for `typescript` at a stream member or
      an upload, and at a nested member of another package; a TypeScript view's
      `onEvent` works, unlike the Rust view's `next_event`, and why.
      `git grep -n "typescript" -- docs/decisions docs/specification docs/book`
      must list no shipped sentence that still says `typescript` or
      `flatbuffers` refuses a nested member.
- [ ] **Step 2:** In `docs/book/nested-members.md`, no story id and no plan
      name; a `ridl` fence that the chapter adds must compile under
      `book_examples` (the chapter's existing fence is reused, so add none).
- [ ] **Step 3: Run** `prim fmt` on the changed files, `prim lint`,
      `just link-check`, `just doc-path-check`, `just story-id-check`,
      `just book-check`, and
      `cargo test -p ridl-cli --test book_examples --no-fail-fast`. Expected:
      PASS.
- [ ] **Step 4: Commit**
      `docs(ridl): nested members in the TypeScript and FlatBuffers outputs`.
