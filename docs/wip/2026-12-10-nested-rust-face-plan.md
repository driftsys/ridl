# Nested Interface Members, Stage 1 (Rust Face and Catalog) Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use
> superpowers:subagent-driven-development (recommended) or
> superpowers:executing-plans to implement this plan task-by-task. Steps use
> checkbox (`- [ ]`) syntax for tracking.

**Goal:** `ridl build --emit rust` and `--emit catalog` of a unit, and of a
system, whose contracts hold nested members succeed; the generated face reaches
an instance by a run-time index; a component that provides an outer interface is
attachable, and a client and a provider exchange every member kind of stage 1 on
two instances over the loopback with no cross-talk.

**Architecture:** The codegen model gains a third slot occupant, `NestedSlot`,
that names the nested interface and lists its instances. The catalog descriptor
gains one row per instance with a back reference (`nested_in`). `ridl-rt` gains
`NestedInstance`, the defaulted constant `Interface::NESTED`,
`InterfaceUse::instance`, a borrowing port adaptor `port::Borrowed` and one
`ReadError` variant. Every generated face holds its interface number in a field.
The outer face holds its port in a `RefCell`, hands out views of the nested face
over `Borrowed`, routes events and claims of an instance by its number, and the
outer `Provider` composes one nested provider per member. The attach table lists
each instance, in the catalog's (number, name) order. The build refusal becomes
emit-aware.

**Tech Stack:** Rust workspace (prost/protox codegen model, planus FlatBuffers
descriptor, proc-macro2/quote emitter, insta), `ridl-loopback`, mdBook.

**Spec:** `docs/wip/2026-12-01-nested-rust-face-design.md` (approved by the
owner on 2026-12-10). Its section 2 is settled and is not reopened here. Where
this plan settles an item of the design's section 6, or departs from the
design's text because the code requires it, the place says so with **Settles
§6** or **Departs from the design**. Executors read the design and this plan
before Task 1, and the record of the previous stage,
[ADR-0037](../decisions/ADR-0037-nested-interface-members.md).

## Global Constraints

- Option C of driftsys/ridl#1512: a component provides and requires the outer
  interface only. `Provides<I>`, `Requires<I>`, `provide` and `require` do not
  change.
- No change of any port trait and of the port key (interface number, ordinal).
  No `Clone` bound on a port type.
- Stage 1 member kinds of a nested interface: command, query, signal, event and
  `fixed`. A stream member (a query whose reply is a stream) and an upload (a
  call with a stream argument) of a nested interface are refused with RIDL-168
  when the build emits `rust`, until driftsys/ridl#1516.
- A `fixed` member of a nested interface is one member per instance, keyed by
  (instance number, ordinal); the face emits no method for it.
- Refused emits for a unit or a system that holds a nested member, after the
  last task: `typescript`, `proto`, `flatbuffers`, `podbuf`, `deployment`,
  `codegen-request` and every codegen plugin. Allowed: the IR dumps,
  `codegen-model`, `catalog` and `rust`. A build that asks for an allowed and a
  refused emit at once writes nothing.
- A contract without nested members: the same catalog bytes and the same catalog
  hash as on main; the generated crate differs only in private items (Task 4
  lists them). Every existing insta snapshot that is not a generated face stays
  as it is.
- Non-goals: `ridl-rt-timed` over instances, the deployment descriptor,
  `system.proto` routes and regions per instance, TypeScript, proto,
  FlatBuffers, podbuf and plugin generation, the bounded form, nesting deeper
  than one level, a target in another unit.
- Every addition passes `cargo xtask freeze check`. When a task changes a dump
  under `freeze/`, it runs `cargo xtask freeze update` and the commit body names
  the surface. Task 2 holds the one exception: the owner approved the break of
  `ridl-descriptor`'s Rust API on 2026-12-10 (see Task 2).
- Prose is plain literal English: comments, rustdoc, docs, commit messages. No
  story id (`E2.14`) and no plan name in `crates/`, `xtask/`, `examples/`,
  `docs/book/`, `docs/design/`, `docs/technotes/`, or a specification the book
  includes; `just story-id-check` enforces it. ADRs and `docs/ROADMAP.md` may
  hold ids.
- Implementers run the focused crate tests each task names,
  `cargo xtask freeze check` when a frozen surface changes, and `just demo` only
  in Task 7. CI runs the full gate (`just build`).
- TDD with a semantic red: a new test first fails on an assertion. Where the
  test needs a type or a function that does not exist yet, the task first adds
  it as a stub that compiles and returns the old behaviour, so the red is an
  assertion.
- Conventional Commits with scopes from `.git-std.toml`; every commit ends with
  `Co-Authored-By: Claude Opus 5.5 <noreply@anthropic.com>`.

### Diagnostic codes

The highest minted code of the `RIDL-1xx` band is RIDL-167
(`crates/ridl-core/src/diag.rs:995`); RIDL-158 is retired (`RETIRED_RIDL_CODES`,
`diag.rs:201`); RIDL-168 is not used anywhere in the workspace or in
`freeze/diagnostics.txt`.

| Code     | Severity | Meaning                                                                                 | Changed in    |
| -------- | -------- | --------------------------------------------------------------------------------------- | ------------- |
| RIDL-167 | error    | narrowed: an emit or a plugin that does not generate nested members yet, at build entry | Tasks 1,2,6,7 |
| RIDL-168 | error    | a stream member or an upload of a nested interface, in a build that emits `rust`        | Task 6 (new)  |

RIDL-167 loses its rsdl site in Task 7 (the rsdl lowering accepts a nested
member). RIDL-168 is listed in `RIDL_PROFILE_CODES`
(`crates/ridlc/tests/corpus.rs:570`) as `Elsewhere`, provoked by a test of
`crates/ridl/tests/nested_refusal.rs`, because it is raised at the build entry
point, as RIDL-167 is.

### Decisions this plan takes

**Settles §6:**

1. **The view mechanism.** `ridl_rt::port::Borrowed<'a, P>` holds
   `&'a core::cell::RefCell<P>` and a copy of the port's `CatalogRef`, and
   implements `Attached`, `Encoded`, `Clock`, `Wakeable`, `SignalReader`,
   `SignalWriter`, `EventSource`, `EventSink` and `Caller` by borrowing the cell
   for the length of one port call. An outer face that has a view to hand out
   holds its port in a `RefCell` (the same field shape as the upload client of
   `face.rs:820-840`), and a view is the nested module's own `Client` or
   `Publisher` over `Borrowed`. `Borrowed`'s `EventSource::next` takes nothing
   from the queue and returns the new `ReadError::Borrowed`, so a view's
   `next_event` fails at once and never drops another instance's occurrence.
2. **Protobuf and FlatBuffers names and ids.** `InteractionSlot.nested = 12`
   (`NestedSlot`), with the messages `NestedSlot`, `NestedTarget`,
   `NestedTargetMember` and `NestedInstanceSlot` (Task 1);
   `table NestedOf { outer: uint32; member: string (required); index: uint32 = null; }`
   and `Interface.nested_in: NestedOf` appended last (Task 2).
3. **Where the nested example lives.** The backend fixture
   `crates/ridl-backend-rust/tests/fixtures/nested_face.ridl`, its checked-in
   face `tests/generated/nested_face.rs`, and the round trip
   `tests/nested_face.rs` (Tasks 5 and 6); the corpus
   `crates/ridlc/tests/corpus/nested-face/`, generated into
   `examples/cabin/generated-nested/` by `just demo` with the gates of the
   `lint_shapes` crate (Task 7). Nothing under
   `xtask/tests/freeze-fixtures/generated/`.
4. **The record.** A new ADR-0038, which amends ADR-0037 decision 7 and its
   Consequences, and adds amendment 24 to ADR-0021 for the `ridl-rt` additions
   (Task 8).

**Settled here because the code requires it (design silent):**

5. The outer interface's `Sizes::MAX_BUFFER_SIZE` and
   `Sizes::EVENT_SOURCE_BUFFER_SIZE` are the largest over its own members and
   every nested interface's, because the outer `serve` reads an instance's
   claim, and the outer event poll reads an instance's occurrence, into the
   outer's buffer. `RESERVATIONS` stays parallel to `MEMBERS`.
6. The outer face registers `Interest::Event(n)` and `Interest::Claim(n)` for
   its own number and for every instance number, because `Wakeable` keys both
   per interface (`crates/ridl-rt/src/port.rs:1043-1046`).
7. Each face module that has a `Client` or a `Provider` gets one `pub(crate)`
   trait, `__RidlFace<E>`, implemented for the interface's marker type under the
   module's own payload predicates over `E`. The outer face calls an instance's
   check registration, event decoding and claim dispatch through it, so a
   generic outer item names one predicate per nested interface
   (`Widget: widget::__RidlFace<P::Encoding>`) and never the nested payload
   types (the reason is the paragraph "A trait's `where` clause is not assumed"
   of `face.rs:96-105`).
8. An outer `Event` enum that has a nested variant derives `Debug`, `Clone` and
   `PartialEq` only, the three every generated `Event` derives
   (`derives.rs:133-159`), because the nested `Event`'s `Copy` and `Eq` are not
   known for a target in another package.
9. The index is a `usize`; the count is an associated constant on `Client` and
   on `Publisher` (`Client::<P>::SLOTS`), not a module constant, so it cannot
   meet the face module's private `SERVE_BUDGET`.
10. `NestedInstance` is `#[non_exhaustive]` with a `const fn new`, so a later
    stage adds a field additively, as `InterfaceUse` does (`attach.rs:36-63`).
11. The refused emits keep the link to driftsys/ridl#1512 in the RIDL-167
    message, because no later stage has an issue number yet.
12. `catalog_hash` does not change: `reduced_unit` already keeps the outer
    interface's `NestedMember` with every instance number
    (`crates/ridl-ir/src/catalog_hash.rs:56-107`), and the nested interface is a
    shape of the unit. Tests pin that a change of an instance number changes the
    hash and that the descriptor's `hash` equals `catalog_hash`.

**Departs from the design:**

- §5.4 lists the reads of the number at `serve.rs:43` and `dispatch.rs:27`.
  `serve` and `dispatch` are free functions with no face field; they keep the
  type constant for the outer interface's own number and read the instance
  numbers from `NESTED` (Task 6). §5.4's list of the other reads is incomplete;
  Task 4 lists every site.
- §5.7 names `Node::register::<I>`. The function is `Loopback::register::<I>`
  (`crates/ridl-loopback/src/lib.rs:497`); `Node` has none (Task 3).
- §3's exception for private code ("except where the number by value (§5.4)
  changes the private helpers of a face module") is read to cover every private
  or `pub(crate)` item of Task 4 (`__ridl_view`, `__RidlFace`, the split
  dispatch), which the uniform number and decision 7 require.
- §7 lists `wire (the catalog schema)` among the surfaces of the catalog change.
  The `wire` dump does not read `catalog.fbs` (`xtask/src/freeze/wire.rs:1-8`);
  the schema is frozen only through `ridl-descriptor`'s Rust API
  (`runtime-crates`), where the change is a break, approved by the owner on
  2026-12-10 (Task 2). The design records this ruling in its section 2.
- §5.3 placed instance rows after their outer row. The owner ruled on 2026-12-10
  to keep the (number, name) order of every row
  (`crates/ridl-descriptor/src/number.rs:41`); `nested_in` names the outer
  interface of a row. `Interface::NESTED` and the attach table follow the same
  order. The design records this ruling in its section 2.

## Review Focus

- **A view's `next_event` and another instance's occurrence.** A view that took
  from the shared queue would consume and drop an occurrence of the outer
  interface or of another instance. Expected: the view fails at once with
  `ReadError::Borrowed` and the occurrence stays for the outer face. Pinned by
  `borrowed_next_takes_nothing` (Task 3) and `a_view_takes_no_event` (Task 5).
- **A runtime that keys `Interest::Event` and `Interest::Claim` per interface.**
  The loopback ignores the number (`crates/ridl-loopback/src/handle.rs:376`), so
  a round trip passes even if the outer face waits only on its own number.
  Expected: the outer face registers every instance number. Pinned by
  `next_event_waits_on_every_instance_number` (Task 5) and
  `serve_waits_on_every_instance_number` (Task 6), over the recording double.
- **A nested payload larger than every outer payload.** The outer claim and
  event buffers would be too short and the claim settled `Transport::Corrupt`.
  Expected: the round trip carries the larger payload. Pinned by
  `outer_buffers_hold_the_largest_nested_payload` (Task 5) and by the `Pair`
  event and query of the round trip fixture (Tasks 5 and 6).
- **An index at or past the count.** `slots(5)` and `slots(usize::MAX)` on
  `[Widget; 5]`. Expected: `None`, no panic and no out-of-bounds read of `ROWS`.
  Pinned by `an_index_past_the_count_is_none` (Task 5).
- **Two views with calls in flight at once.** A `RefCell` borrow held across a
  poll would panic when the second view sends. Expected: both calls resolve with
  their own replies. Pinned by `two_borrowed_ports_interleave` (Task 3) and
  `two_views_call_at_the_same_time` (Task 6).

---

## Pre-flight

- [ ] `git -C /Users/sebastientasson/Workspace/driftsys/ridl-1512 log --oneline -3`
      shows
      `67e4cf283 docs(ridl): plan the Rust face of nested interface
      members, stage 1`
      on top of
      `b811b1def docs(ridl): design the Rust face
      of nested interface members, stage 1`
      and `cc276599e chore(release):
      0.25.0`.
- [ ] `./bootstrap` has run in the worktree (hooks, `prim`, the pinned tools).
- [ ] `cargo test -p ridl-backend-rust --test interaction_face` and
      `cargo test -p ridl --test nested_refusal` pass.
- [ ] `cargo xtask freeze check` passes before any change.
- [ ] The pull request description states the owner's approval (2026-12-10) of
      the `ridl-descriptor` Rust API break of Task 2 and its reason, as "Approve
      a break" in `freeze/README.md` asks.

---

### Task 1: Codegen protocol and the emit-aware refusal

**Files:**

- Modify: `crates/ridl-ir/proto/ridl/codegen/v1/model.proto:556-563`
  (`InteractionSlot`) and new messages after it
- Modify: `crates/ridl-ir/src/lib.rs:913-927` (add `Package::instance_row_name`
  beside `instance_name`)
- Modify: `crates/ridl-ir/src/codegen/lower.rs:1079-1110` (the nested arm; it
  takes no `row`)
- Modify: every exhaustive `match` on `v1::interaction_slot::Occupant` that the
  new arm breaks (the compiler names them; candidates are in
  `crates/ridl-backend-rust/src/`, `crates/ridl-backend-ts/src/`,
  `crates/ridl-ir/src/class.rs`, `crates/ridl-ir/src/codegen/proto3.rs`,
  `crates/ridlc/src/design_lints/limits.rs`): a nested slot is skipped like a
  retired one
- Modify: `crates/ridlc/src/lib.rs:750-797` (`Emit::accepts_nested_members`) and
  `:1681-1702` (the refusal)
- Modify: `crates/ridlc/src/design_lints/nested.rs:20-48` (the message names the
  refused emit or plugin)
- Modify: `crates/ridl-core/src/diag.rs:986-996` (RIDL-167 doc comment)
- Modify: `crates/ridlc/tests/corpus.rs:681-690` (RIDL-167 reason text)
- Test: `crates/ridl-ir/src/codegen/tests.rs`,
  `crates/ridl/tests/nested_refusal.rs`
- Regenerate: `freeze/codegen-protocol.txt`

**Interfaces:**

- Consumes: `v2::Package::instances()` and `instance_name`
  (`crates/ridl-ir/src/lib.rs:873-927`).
- Produces:
  - `pub fn instance_row_name(&self, slot: &InstanceSlot<'_>) -> String` on
    `v2::Package`: `instance_name(slot)`, prefixed `service:` when
    `slot.shape.service` is `Some`. Task 2's catalog rows and the
    `NestedInstanceSlot.catalog_name` below both read it.
  - The messages below (prost types `v1::NestedSlot`, `v1::NestedTarget`,
    `v1::NestedTargetMember`, `v1::NestedInstanceSlot`, and the arm
    `v1::interaction_slot::Occupant::Nested(Box<v1::NestedSlot>)` or unboxed, as
    prost generates it).
  - `Emit::accepts_nested_members(self) -> bool`, an exhaustive `match` with no
    wildcard arm and the same two `#[deny]` lints as `ir_dump_suffix`
    (`lib.rs:775-778`). In this task it is `true` for `IrJson`, `IrText`,
    `IrBinary` and `CodegenModel`; Task 2 adds `Catalog`, Task 6 adds `Rust`.
  - `design_lints::nested_refusals(packages, sites, refused: &str)`, where
    `refused` is the first refused `--emit` value as the CLI spells it, or
    `codegen plugin <name>`.

```proto
message InteractionSlot {
  // ridl §11: one sequence, tombstones counted.
  uint32 ordinal = 1;
  oneof occupant {
    Interaction interaction = 10;
    Retired retired = 11;
    // A nested interface member (ADR-0037): it holds an ordinal, has no
    // `MEMBERS` row and carries no channel.
    NestedSlot nested = 12;
  }
}

message NestedSlot {
  Spellings name = 1;
  string doc = 2;
  NestedTarget target = 3;
  // The count N of `[Interface; N]`; absent for the named form.
  optional uint32 count = 4;
  // One element for the named form; `count` elements in index order.
  repeated NestedInstanceSlot instances = 5;
  repeated DocLink links = 20;
  repeated DocLink see = 21;
  repeated string since = 22;
  // Always empty, as on `Interface` (ADR-0028).
  repeated Rule rules = 23;
}

message NestedTarget {
  // The canonical `pkg.Name` of the nested interface.
  string reference = 1;
  // The package that declares it.
  string package = 2;
  // Its declared name.
  Spellings name = 3;
  // Its live interactions, in ordinal order; empty when no package of the
  // scope declares it.
  repeated NestedTargetMember members = 4;
}

message NestedTargetMember {
  uint32 ordinal = 1;
  Kind kind = 2;
  // A stream parameter or a stream reply.
  bool streamed = 3;
}

message NestedInstanceSlot {
  uint32 number = 1;
  bool provisional = 2;
  // The lock key below the outer interface: `slots.2`, `slot0`.
  string key = 3;
  // The instance's row name in the catalog descriptor:
  // `cluster.Screen.slots.2`, `service:app.Doors.left`.
  string catalog_name = 4;
}
```

No enum gains a value, so the `<enum> values` lines of the dump stay (see "Lines
that a compatible change removes" in `freeze/README.md`).

- [ ] **Step 1: Add the messages and the oneof arm to `model.proto`, and the
      arms the compiler asks for elsewhere**

Each new arm skips the nested slot. `lower.rs` still produces an `Interaction`
for the member.

Run: `cargo build -p ridl-ir -p ridl-backend-rust -p ridl-backend-ts -p ridlc`
Expected: builds.

- [ ] **Step 2: Write the failing lowering tests**

In `crates/ridl-ir/src/codegen/tests.rs`, with a hand-built `v2::Package` in the
style of `package()` (line 32): unit `app`, package `app`, `Widget` with a
signal (ordinal 1) and a command (ordinal 2), and `Screen` with a signal
`brightness` (ordinal 1), `slots : [Widget; 2]` (ordinal 2, numbers 7 and 8) and
a command `go` (ordinal 3).

```rust
#[test]
fn a_nested_member_lowers_to_a_nested_slot() {
    let model = lower(&nested_package(), &[]);
    let screen = interface_named(&model, "Screen");
    let Some(v1::interaction_slot::Occupant::Nested(slot)) = &screen.slots[1].occupant else {
        panic!("slot 2 is not nested: {:?}", screen.slots[1]);
    };
    assert_eq!(screen.slots[1].ordinal, 2);
    assert_eq!(slot.name.as_ref().unwrap().snake, "slots");
    assert_eq!(slot.count, Some(2));
    let target = slot.target.as_ref().unwrap();
    assert_eq!((target.reference.as_str(), target.package.as_str()), ("app.Widget", "app"));
    assert_eq!(
        target.members.iter().map(|m| (m.ordinal, m.kind, m.streamed)).collect::<Vec<_>>(),
        [(1, v1::Kind::Signal as i32, false), (2, v1::Kind::Command as i32, false)],
    );
    let instances: Vec<_> = slot.instances.iter()
        .map(|i| (i.number, i.key.as_str(), i.catalog_name.as_str())).collect();
    assert_eq!(instances, [(7, "slots.0", "Screen.slots.0"), (8, "slots.1", "Screen.slots.1")]);
}

#[test]
fn a_nested_slot_takes_no_members_row() {
    let model = lower(&nested_package(), &[]);
    let screen = interface_named(&model, "Screen");
    let rows: Vec<u32> = screen.slots.iter().filter_map(|s| match &s.occupant {
        Some(v1::interaction_slot::Occupant::Interaction(i)) => Some(i.row),
        _ => None,
    }).collect();
    assert_eq!(rows, [0, 1], "`go` is row 1, not row 2");
}

#[test]
fn an_inline_shape_instance_row_name_is_a_service_key() { /* `service Doors { left : Widget }`:
    catalog_name == "service:app.Doors.left" */ }
```

Add the helpers `nested_package()` and `interface_named()` to the test module.

- [ ] **Step 3: Run them to verify they fail**

Run: `cargo test -p ridl-ir nested` Expected: FAIL — `slot 2 is not nested`, and
the row assertion reads `[0, 1, 2]`, because the member is lowered as an
interaction with a row.

- [ ] **Step 4: Implement `instance_row_name` and the nested arm in `lower.rs`**

The arm resolves `interface_ref` (bare: in `home`; qualified: in `home` or
`others` by package prefix) with the same lookup `TypeRef` resolution uses, and
does not advance `row`. A target no package of the scope declares lowers with an
empty `members`.

- [ ] **Step 5: Run the lowering tests**

Run: `cargo test -p ridl-ir` Expected: PASS.

- [ ] **Step 6: Write the failing refusal tests**

In `crates/ridl/tests/nested_refusal.rs`, replace
`build_refuses_every_code_emit` (line 96) with:

```rust
const REFUSED: &[&str] = &["rust", "typescript", "proto", "flatbuffers", "podbuf",
                           "catalog", "codegen-request"];

#[test]
fn build_refuses_each_emit_that_does_not_generate_nested_members() {
    for emit in REFUSED {
        // as today, and also:
        assert!(stderr.contains(&format!("`{emit}`")), "{emit} is named:\n{stderr}");
    }
}

#[test]
fn build_writes_the_codegen_model_of_a_nested_unit() {
    let (code, _, stderr) = build(&fixture("unit"), out.path(), "codegen-model");
    assert_eq!(code, 0, "stderr:\n{stderr}");
    let json = std::fs::read_to_string(out.path().join("app.codegen.json")).unwrap();
    assert!(json.contains("\"nested\""), "{json}");
}

#[test]
fn an_allowed_emit_beside_a_refused_one_writes_nothing() {
    for emit in REFUSED { /* `--emit codegen-model --emit {emit}`: exit 1, RIDL-167,
                              holds_nothing(out) */ }
}
```

Use the artifact name `ridl build` writes for the model (`Emit::CodegenModel`
doc, `lib.rs:689`); adjust the file name to what the build writes.

- [ ] **Step 7: Run them to verify they fail**

Run: `cargo test -p ridl --test nested_refusal` Expected: FAIL — `codegen-model`
exits 1 with RIDL-167, and the message does not name the emit.

- [ ] **Step 8: Implement the emit-aware refusal**

At `lib.rs:1689`: refuse when `has_nested_member(&packages)` and either a
resolved plugin exists or a requested emit has
`accepts_nested_members() ==
false`; name the first such emit in request order,
else the first plugin. The message reads:
``nested interface members are not generated for `<refused>`
yet: `<Shape>.<member>` nests `<Target>`, so this build wrote nothing — build
with an emit that generates them, or remove the member (driftsys/ridl#1512)``.
Rewrite the RIDL-167 doc comment and the corpus reason text to state the emit
rule; the rsdl site stays until Task 7.

- [ ] **Step 9: Run the tests and refresh the protocol dump**

Run:
`cargo test -p ridl --test nested_refusal && cargo test -p ridlc && cargo
xtask freeze update && cargo xtask freeze check`
Expected: PASS; `git diff --stat freeze/` shows only `codegen-protocol.txt` with
added lines.

**Done when:** a nested slot appears in the codegen model with its target,
count, instances and no `MEMBERS` row; `--emit codegen-model` writes the model
for a nested unit; every other code emit still exits 1, names itself and writes
nothing, alone and beside `codegen-model`; the protocol dump only gains lines.

- [ ] **Step 10: Commit**

```bash
git add crates freeze/codegen-protocol.txt
git commit -F - <<'EOF'
feat(ridl-ir): carry nested members in the codegen model

Add the `nested` occupant of `InteractionSlot`, which names the nested
interface, its member kinds and its instances, and takes no `MEMBERS`
row. The build refusal of nested members is now per emit:
`--emit codegen-model` writes the model, and every other code emit
names itself in RIDL-167 and writes nothing.

Surface: codegen-protocol (lines added).

Co-Authored-By: Claude Opus 5.5 <noreply@anthropic.com>
EOF
```

---

### Task 2: Catalog rows per instance, and the catalog readers

> **The owner approved this break on 2026-12-10.** Appending `nested_in` to
> `table Interface` adds a public field to the planus-owned struct
> `ridl_descriptor::Interface` (`crates/ridl-descriptor/src/generated.rs:3238`),
> which has public fields and no `#[non_exhaustive]`. `cargo semver-checks`
> reports `constructible_struct_adds_field`, a major break, on `runtime-crates`
> (the workspace's own `crates/ridl-transport-ws/tests/descriptor.rs:40` builds
> `Interface { .. }` by a struct literal). The wire format stays additive: a
> reader that ignores `nested_in` reads plain interfaces. This task follows
> "Approve a break" in `freeze/README.md`: it deletes the `runtime-crates` row
> of `freeze/surfaces.toml` in this pull request and keeps the name in
> `required`; a follow-up pull request restores the row with the merge commit as
> its `baseline`.

**Files:**

- Modify: `crates/ridl-descriptor/schema/catalog.fbs:101-114` (table `NestedOf`
  before `Interface`; field `nested_in` appended to `Interface`)
- Regenerate: `crates/ridl-descriptor/src/generated.rs` with
  `cargo xtask descriptor-codegen`
- Modify: `crates/ridl-descriptor/src/lower.rs:82-131` (instance rows),
  `:218-226` (comment of the skipped `NestedMember` arm), and
  `crates/ridl-descriptor/src/number.rs:25-60` (instance rows join the (number,
  name) sort; the zero rule covers instance numbers)
- Modify: struct literals of `ridl_descriptor::Interface` that the new field
  breaks (`lower.rs:117`, `crates/ridl-descriptor/src/describe.rs` tests,
  `crates/ridl-descriptor/tests/round_trip.rs`,
  `crates/ridl-descriptor/tests/verify.rs`,
  `crates/ridl-transport-ws/tests/descriptor.rs:40`; the compiler names the
  rest): `nested_in: None`. The literal at `number.rs:81` is an IR
  `ridl_ir::v2::Interface` and does not change.
- Modify: `crates/ridlc/src/lib.rs` (`Emit::Catalog` accepts nested members)
- Test: `crates/ridl-descriptor/src/lower.rs` tests (or its `tests/` target, as
  the crate's other lowering tests are placed),
  `crates/ridl-ir/src/catalog_hash.rs` tests,
  `crates/ridl-transport-ws/tests/descriptor.rs`,
  `crates/ridl-loopback/src/node.rs` tests (line 363),
  `crates/ridl/tests/nested_refusal.rs`
- Modify: `freeze/surfaces.toml` (delete the `runtime-crates` row, keep the name
  in `required`)

**Interfaces:**

- Consumes: `Package::instances()`, `Package::instance_row_name` (Task 1).
- Produces: in the descriptor, one `Interface` row per instance: `name` =
  `instance_row_name`, `number` and `provisional` from the instance, `members`
  and `reserved_ordinals` those of the nested interface,
  `nested_in =
  NestedOf { outer, member, index }` (`index` absent for the
  named form). The outer row lists no member for the nested ordinal. Row order:
  every row, an instance row included, in (number, name) order, as today;
  `nested_in` says which outer interface a row belongs to. Task 5's `NESTED`
  constant and Task 7's attach table follow the same order.

```fbs
// The place of a nested interface instance (ADR-0037, ADR-0038).
table NestedOf {
  // The number of the outer interface.
  outer: uint32;
  // The nested member's name.
  member: string (required);
  // The index of the instance; absent for the named form.
  index: uint32 = null;
}
```

- [ ] **Step 1: Add the schema items, regenerate, fill `nested_in: None` at
      every literal**

Run:
`cargo xtask descriptor-codegen && cargo build -p ridl-descriptor -p
ridl-transport-ws -p ridl-loopback --all-features`
Expected: builds; no row has `nested_in` yet.

- [ ] **Step 2: Write the failing descriptor tests**

With the IR of Task 1's `nested_package()` shape (built by hand in the
descriptor crate's tests; `Screen` number 3, `Widget` number 1, `slots` numbers
7 and 8, and a `slot0 : Widget` number 5):

```rust
#[test]
fn each_instance_is_a_row_in_number_order() {
    let catalog = verify_lowered(&nested_packages());
    let rows: Vec<(String, u32, Option<(u32, String, Option<u32>)>)> = /* name, number, nested_in */;
    assert_eq!(rows, [
        ("Widget".into(), 1, None),
        ("Screen".into(), 3, None),
        ("Screen.slot0".into(), 5, Some((3, "slot0".into(), None))),
        ("Screen.slots.0".into(), 7, Some((3, "slots".into(), Some(0)))),
        ("Screen.slots.1".into(), 8, Some((3, "slots".into(), Some(1)))),
    ]);
}

#[test]
fn an_instance_row_has_the_members_of_the_nested_interface() {
    // members and reserved_ordinals of "Screen.slots.1" equal those of "Widget"
}

#[test]
fn the_outer_row_lists_no_member_for_the_nested_ordinal() {
    // the ordinals of Screen's members do not contain the `slots` ordinal
}

#[test]
fn an_instance_numbered_zero_is_refused() { /* LowerError::ZeroNumber names "Screen.slots.0" */ }

#[test]
fn a_contract_without_nested_members_has_no_back_reference() {
    // the existing lowering fixture: every row's nested_in() is None and the
    // row list equals the shapes in (number, name) order
}
```

In `crates/ridl-ir/src/catalog_hash.rs` tests:

```rust
#[test]
fn the_hash_covers_each_instance_number() {
    // two packages equal but for one instance number: the hashes differ
}
```

In `crates/ridl-transport-ws/tests/descriptor.rs`:

```rust
#[test]
fn an_instance_row_is_served_as_an_interface() {
    // catalog() plus a row number 7, nested_in Some(NestedOf { outer: 1, .. }),
    // with the member list of `I`: t.member(InterfaceNo(7), Ordinal(3)) ==
    // Some((Kind::Command, Some(Duration::from_secs(1))))
}
```

In `crates/ridl-loopback/src/node.rs` tests:

```rust
#[test]
fn an_instance_row_gets_its_timings_under_its_own_number() {
    // record_timings over catalog bytes (ridl_descriptor::finish) with an
    // instance row 7 whose signal has min/max: the store holds the timing
    // under (InterfaceNo(7), Ordinal(1))
}
```

- [ ] **Step 3: Run them to verify they fail**

Run:
`cargo test -p ridl-descriptor nested instance && cargo test -p ridl-ir
the_hash_covers && cargo test -p ridl-transport-ws --all-features --test
descriptor && cargo test -p ridl-loopback --all-features instance_row`
Expected: the descriptor tests FAIL on the row list (no instance rows; the zero
rule does not fire). The hash, transport and loopback tests may already pass,
because those readers treat every row alike; record which, and keep each as a
guard.

- [ ] **Step 4: Implement the rows in `lower.rs` and the order and the zero rule
      in `number.rs`**

`unit_shapes` (or a row list built beside it) adds one entry per instance from
`package.instances()`, and the one sort by (number, name) orders every row.
`first_zero` also reports an instance whose number is 0, under its row name.
Update the doc comment at `lower.rs:80-86`.

- [ ] **Step 5: Let `--emit catalog` through, and test it**

`Emit::Catalog` in `accepts_nested_members` is `true`. In
`crates/ridl/tests/nested_refusal.rs`, remove `catalog` from `REFUSED` and add:

```rust
#[test]
fn build_writes_the_catalog_of_a_nested_unit() {
    // `--emit catalog` of fixture("unit"): exit 0, `app.catalog.binfb`
    // written; `ridl describe` of it (or ridl_descriptor::verify in the test)
    // shows the rows "Screen.slots.0" and "Screen.slots.1"
}
```

Run: `cargo test -p ridl --test nested_refusal` — FAIL before the `Emit` change,
PASS after.

- [ ] **Step 6: Run the crate tests and the freeze check**

Run:
`cargo test -p ridl-descriptor --all-features && cargo test -p ridl-ir &&
cargo test -p ridl-transport-ws --all-features && cargo test -p ridl-loopback
--all-features && cargo xtask freeze check`
Expected: tests PASS. With the `runtime-crates` row deleted, the freeze check
passes and prints the notice for the row-less surface; the `wire` line
`catalog-hash veh.cabin 59b9f924…` is unchanged, and so is
`freeze/generated/cabin/__ridl_instances.rs`, which embeds the cabin catalog
bytes: that equality is the byte test of design §7 for a contract without nested
members.

**Done when:** a nested unit's catalog has one row per instance with its number,
the nested interface's members and the back reference, sorted with every other
row by (number, name); a contract without nested members has the same rows,
bytes and hash as before; the transport and the loopback read an instance row as
an interface; the pull request description states the approved break.

- [ ] **Step 7: Commit**

```bash
git add crates freeze
git commit -F - <<'EOF'
feat(ridl-descriptor)!: list each nested interface instance in the catalog

Add `NestedOf` and the `nested_in` field of `Interface` to the catalog
schema, and lower one row per instance of a nested member, with the
members of the nested interface, in the (number, name) order of every
row. `--emit catalog`
accepts a unit that holds a nested member.

BREAKING CHANGE: a Rust value of `ridl_descriptor::Interface` built
field by field must add `nested_in`. The wire format stays additive: a
reader that ignores the field reads each instance row as a plain
interface.

Surface: runtime-crates (break approved in the pull request; row
removed from freeze/surfaces.toml until the merge).

Co-Authored-By: Claude Opus 5.5 <noreply@anthropic.com>
EOF
```

---

### Task 3: `ridl-rt` additions and the loopback registration

**Files:**

- Modify: `crates/ridl-rt/src/contract.rs:184-197` (`NestedInstance`, `NESTED`)
- Modify: `crates/ridl-rt/src/attach.rs:51-63` (`InterfaceUse::instance`)
- Modify: `crates/ridl-rt/src/port.rs` (`Borrowed` after the forwarding impls
  that end near line 1550; `ReadError::Borrowed` at lines 1070-1111)
- Modify: `crates/ridl-rt/src/lib.rs:180-189` and `:299-310` (the `ReadError`
  matches of the exhaustiveness doctests gain the variant)
- Modify: `crates/ridl-loopback/src/lib.rs:485-505` (`register` also registers
  each `I::NESTED` entry)
- Test: `crates/ridl-rt/tests/borrowed_port.rs` (new),
  `crates/ridl-rt/src/contract.rs` and `attach.rs` test modules,
  `crates/ridl-loopback/tests/freshness.rs` (or the test file that already
  covers `register`)

**Interfaces:**

- Consumes: nothing from earlier tasks.
- Produces:

```rust
// contract.rs
#[derive(Clone, Copy, Debug)]
#[non_exhaustive]
pub struct NestedInstance {
    pub number: InterfaceNo,
    pub name: &'static str,          // the catalog row name
    pub members: &'static [Member],  // the nested interface's MEMBERS
}
impl NestedInstance {
    pub const fn new(number: InterfaceNo, name: &'static str, members: &'static [Member]) -> Self;
}
pub trait Interface {
    // ... unchanged items ...
    /// The instances of the interface's nested members, in the order of the
    /// catalog rows; empty for an interface without one.
    const NESTED: &'static [NestedInstance] = &[];
}

// attach.rs
impl InterfaceUse {
    pub const fn instance<I: Interface>(instance: &'static NestedInstance, role: Role) -> Self;
    // catalog: I::CATALOG; number, name, members: the instance's
}

// port.rs
pub struct Borrowed<'a, P> { /* cell: &'a RefCell<P>, catalog: CatalogRef */ }
impl<'a, P: Attached> Borrowed<'a, P> {
    pub fn new(cell: &'a core::cell::RefCell<P>) -> Self;
}
// impls, each `where P: <same trait>`: Attached, Encoded (Encoding = P::Encoding),
// Clock, Wakeable, SignalReader, SignalWriter, EventSource, EventSink, Caller.
// EventSource::next returns Err(ReadError::Borrowed) and does not touch P;
// subscribe and unsubscribe forward.

#[non_exhaustive]
pub enum ReadError {
    // ... existing variants ...
    /// The port is a [`Borrowed`] view of a nested interface instance, which
    /// takes no occurrence from the event queue: the face that owns the port
    /// takes every occurrence and routes it by interface number. Nothing was
    /// consumed.
    Borrowed,
}
```

- [ ] **Step 1: Add the items as stubs**

`NESTED` with its default, `NestedInstance` and `new`, `InterfaceUse::instance`
returning `of::<I>(role)` (stub: the outer's number), `Borrowed` with every impl
forwarding, `next` included (stub), and the `ReadError::Borrowed` variant.

Run: `cargo build -p ridl-rt --all-features` Expected: builds.

- [ ] **Step 2: Write the failing tests**

`crates/ridl-rt/tests/borrowed_port.rs`, over a small recording port defined in
the file (it implements the nine traits and logs each call with its interface
number):

```rust
#[test]
fn borrowed_next_takes_nothing() {
    let cell = RefCell::new(Recorder::with_queued_occurrence(InterfaceNo(3)));
    let mut view = Borrowed::new(&cell);
    let mut buf = [0u8; 8];
    assert_eq!(EventSource::next(&mut view, &mut buf), Err(ReadError::Borrowed));
    assert_eq!(cell.borrow().queued(), 1, "the occurrence stays queued");
}

#[test]
fn borrowed_forwards_each_call_with_its_interface_number() {
    // read, set, raise, subscribe, command, query through Borrowed with
    // InterfaceNo(7): the recorder's log holds each call with InterfaceNo(7);
    // `Caller::expire_at` is forwarded too (its default body drops the
    // deadline, port.rs `Caller::expire_at`), so the log holds it
}

#[test]
fn two_borrowed_ports_interleave() {
    let cell = RefCell::new(Recorder::default());
    let (mut a, mut b) = (Borrowed::new(&cell), Borrowed::new(&cell));
    let ca = Caller::command(&mut a, InterfaceNo(7), Ordinal(2), &[1], None).unwrap();
    let cb = Caller::command(&mut b, InterfaceNo(9), Ordinal(2), &[2], None).unwrap();
    assert_ne!(ca, cb);
    // Each call borrows the cell for its own length only, so the two views
    // reach the port in turn without a `BorrowMutError` panic.
    assert_eq!(Caller::ack(&mut b, cb), cell.borrow().ack_of(cb));
    assert_eq!(Caller::ack(&mut a, ca), cell.borrow().ack_of(ca));
}

#[test]
fn the_catalog_is_the_borrowed_ports() { /* Attached::catalog(&view) == cell.borrow().catalog() */ }
```

In `attach.rs` tests:

```rust
#[test]
fn an_instance_use_copies_the_instance() {
    // I::NESTED = [NestedInstance::new(InterfaceNo(7), "S.slots.0", MEMBERS)]:
    // InterfaceUse::instance::<I>(&I::NESTED[0], Role::Provided) has number 7,
    // name "S.slots.0", members == MEMBERS, catalog == I::CATALOG
}
```

In `contract.rs` tests: `an_interface_has_no_nested_instance_by_default`
(`<Plain as Interface>::NESTED.is_empty()`).

In the loopback's `register` test file:

```rust
#[test]
fn register_records_the_timings_of_each_instance() {
    // an Interface impl with NESTED = [instance 7 with a timed signal]:
    // after rt.register::<I>(), a read of (7, 1) reports Fresh/Stale against
    // the member's bound, not Unbounded
}
```

- [ ] **Step 3: Run them to verify they fail**

Run:
`cargo test -p ridl-rt --all-features --test borrowed_port && cargo test
-p ridl-rt --all-features --lib && cargo test -p ridl-loopback --all-features
register`
Expected: FAIL — `next` forwards and consumes, `instance` reports the outer
number, and the loopback reads `Unbounded` for instance 7.

- [ ] **Step 4: Implement `next`, `instance` and `register`**

Each `Borrowed` method holds its `borrow` or `borrow_mut` for the one call only.
`register` runs its loop for `I::NUMBER` and `I::MEMBERS`, then for each entry
of `I::NESTED` with its number and members.

- [ ] **Step 5: Run the tests, the doctests and the freeze check**

Run:
`cargo test -p ridl-rt --all-features && cargo test -p ridl-rt
--no-default-features && cargo test -p ridl-loopback --all-features && cargo
xtask freeze check`
Expected: PASS; `runtime-crates` reports additions only for `ridl-rt` and
`ridl-loopback` (after Task 2 the surface is not compared until its row returns;
then run `cargo semver-checks -p ridl-rt --baseline-rev
cc276599e` by hand and
expect no break).

**Done when:** a `Borrowed` view forwards every call with the number it is
given, takes no event, and two views over one cell interleave calls; `NESTED`
defaults to empty; `InterfaceUse::instance` copies the instance;
`Loopback::register` covers the instances; the exhaustiveness doctests name the
new variant.

- [ ] **Step 6: Commit**

```bash
git add crates/ridl-rt crates/ridl-loopback
git commit -F - <<'EOF'
feat(ridl-rt): describe nested interface instances and borrow a port

Add `NestedInstance` and the defaulted constant `Interface::NESTED`,
`InterfaceUse::instance` for an attach table row of an instance, and
`port::Borrowed`, which shares one port in a `RefCell` between views and
takes no event (`ReadError::Borrowed`). `Loopback::register` records the
timings of each instance of the interface.

Surface: runtime-crates (additions).

Co-Authored-By: Claude Opus 5.5 <noreply@anthropic.com>
EOF
```

---

### Task 4: The interface number by value, and the private routines of a face

No nested member is generated yet. This task changes the private code of every
face module, so the checked-in faces and the frozen generated crates are
regenerated.

**Files:**

- Modify: `crates/ridl-backend-rust/src/face.rs` — `client` (fields at :841-846,
  reads at :620, :678, :750, :830), `publisher` (fields at :1388-1392, reads at
  :1259, :1302, :1334, :1349), `interface_number` (:1609) stays for `new`
- Modify: `crates/ridl-backend-rust/src/face/poll.rs` (`send_<name>` takes the
  number, :25 and :127; `poll_next_event` takes it, :206-268)
- Modify: `crates/ridl-backend-rust/src/face/futures.rs` (each call future and
  `NextEvent` hold the number; the re-sends at :225 and :437, the wait at :762)
- Modify: `crates/ridl-backend-rust/src/face/upload.rs:50` and `upload_query.rs`
  (the send reads the field)
- Modify: `crates/ridl-backend-rust/src/face/dispatch.rs` (split the per-claim
  match out of the loop, :319-352)
- Modify: `crates/ridl-backend-rust/src/face/blocking.rs` (the blocking client's
  view constructor)
- Regenerate: `crates/ridl-backend-rust/tests/generated/*.rs`
  (`RIDL_UPDATE_GENERATED=1 cargo test -p ridl-backend-rust --test
  interaction_face_regeneration`;
  the same for the other regeneration tests), `freeze/generated/*`
  (`cargo xtask freeze update`)
- Modify: `crates/ridl-backend-rust/tests/support/doubles.rs` (the number on
  each logged call, and a recording publisher port; Step 2)
- Test: `crates/ridl-backend-rust/tests/interaction_face.rs`

**Interfaces:**

- Consumes: nothing from Tasks 1 to 3.
- Produces, in every face module (all `pub(crate)` or private; no public item
  changes):
  - `Client` and `Publisher` gain the field
    `iface: ::ridl_rt::contract::InterfaceNo`; `Bind::new` sets it from
    `<Iface as Interface>::NUMBER`.
  - `impl<P: <struct bounds>> Client<P> { #[allow(dead_code)] pub(crate) fn
    __ridl_view(port: P, iface: InterfaceNo) -> Self }`,
    in an impl block with the struct's port bounds only and no encoding
    predicates; it checks no catalog and registers no check. The same on
    `Publisher<W>`, and on `blocking::Client<P>` as
    `__ridl_view(inner: super::Client<P>, timeout:
    Option<::std::time::Duration>) -> Self`.
  - `send_<name>(__port: &mut P, __iface: InterfaceNo, <arg>: &T)`;
    `poll_next_event(port: &mut P, iface: InterfaceNo)`.
  - `pub(crate) trait __RidlFace<E: ::ridl_rt::encoding::Encoding>`, implemented
    for `super::<Iface>` under the module's encoding predicates written over
    `E`, with the routines the module has:
    - `fn register_checks<P: ::ridl_rt::port::SignalReader>(port: &P, iface: InterfaceNo)`
      when the interface has a signal;
    - `fn decode_event(occurrence: &::ridl_rt::port::RawOccurrence, bytes: &[u8])
      -> Result<Event, ::ridl_rt::port::ReadError>`
      when it has an event (the ordinal match of `poll_next_event` today; the
      number is checked by the caller);
    - `fn dispatch_claim<H, Pr: Provider>(h: &mut H, p: &mut Pr, claim:
      &::ridl_rt::port::Claim, buf: &mut [u8]) -> Result<(),
      ::ridl_rt::port::SettleError> where H: Handler + Encoded<Encoding = E>`
      when it has a command or a query and no stream member and no upload (the
      `match claim.ord` of `dispatch` today).
  - The module's own `Bind::new`, `poll_next_event` and `dispatch` call these
    routines through the trait, so each is used and one code path decodes.
  - `encoding_bounds_over(encoding: &TokenStream, iface, payloads)` in
    `face.rs`, which `encoding_bounds` calls with `P::Encoding`.

- [ ] **Step 1: Add `__ridl_view` as a stub and regenerate the fixtures**

The stub ignores `iface` and builds the face as `new` does, without the catalog
check. Regenerate the checked-in faces.

Run: `cargo test -p ridl-backend-rust --test interaction_face` Expected: PASS
(no behaviour changed).

- [ ] **Step 2: Write the failing test**

In `crates/ridl-backend-rust/tests/interaction_face.rs`, over `RecordingPorts`
(`tests/support/doubles.rs:95`). Today that double logs only `Caller`,
`StreamCaller` and `Wakeable` calls, and no `Op` carries an interface number,
and it implements neither `SignalWriter` nor `EventSink`. So first: log `read`,
`subscribe` and `unsubscribe` too, add the number to `Command`, `Query` and the
new variants, give `Op` an `iface(&self) ->
Option<InterfaceNo>` (`None` for an
op keyed by correlation alone), and add a recording publisher double over the
loopback's writer and sink handles that logs `set`, `invalidate` and `raise`
with their numbers. The test asserts that every `Some` number is `n` and that
each of the seven calls below logged at least one op with a number. The module
and type paths below are illustrative; use the ones the test file already uses
(`generated::…`).

```rust
#[test]
fn a_view_reads_and_writes_under_the_number_it_was_given() {
    let n = InterfaceNo(42);
    let mut client = cabin::Client::__ridl_view(recording_ports(), n);
    let _ = client.temperature();
    let _ = cabin::Subscribe::subscribe_warning(&mut client);
    let _ = client.set_level(Level::new(3).unwrap());
    let _ = client.average(Window::new(5).unwrap());
    let mut publisher = cabin::Publisher::__ridl_view(recording_ports(), n);
    let _ = publisher.temperature(Temperature::new(20).unwrap());
    let _ = publisher.warning(warning());
    let _ = cabin::Invalidate::invalidate_temperature(&mut publisher);
    for op in take(&log) {
        assert_eq!(op.iface(), n, "{op:?} used another number");
    }
}

#[test]
fn a_busy_call_is_sent_again_under_the_views_number() {
    // the port answers SendError::Busy once; the future's next poll sends;
    // the logged send carries InterfaceNo(42)
}
```

- [ ] **Step 3: Run them to verify they fail**

Run: `cargo test -p ridl-backend-rust --test interaction_face view` Expected:
FAIL — the log shows Cabin's own number.

- [ ] **Step 4: Implement the field, the number parameters, the trait and the
      split**

Every site listed under **Files** reads `self.iface` (a face), the future's
field (a future), or the parameter (a free function). `__ridl_view` stores the
number. Write `__RidlFace` and route `new`, `poll_next_event` and `dispatch`
through it. A `non_camel_case_types` lint on `__RidlFace` gets an `#[allow]` on
the trait.

- [ ] **Step 5: Regenerate and run the backend tests**

Run:
`RIDL_UPDATE_GENERATED=1 cargo test -p ridl-backend-rust --test
interaction_face_regeneration && cargo test -p ridl-backend-rust`
Expected: PASS. Every other regeneration test in `tests/` is run the same way.

- [ ] **Step 6: Refresh the frozen generated crates and check the surface**

Run: `cargo xtask freeze update && cargo xtask freeze check` Expected: PASS;
`git diff --stat freeze/` shows `freeze/generated/cabin/*` and
`freeze/generated/veh-cluster/*` only; `generated-crate` reports no API break.

**Done when:** every number a face or a future sends, reads, subscribes, waits
on or raises under comes from the face's field; a face built by `__ridl_view`
uses the number it was given in each of those calls, a busy re-send included;
the public API of every generated crate is unchanged.

- [ ] **Step 7: Commit**

```bash
git add crates/ridl-backend-rust freeze/generated
git commit -F - <<'EOF'
refactor(ridl-backend-rust): hold the interface number in each face

`Client`, `Publisher` and every call future read the interface number
from a field that `new` sets from the type's constant. Each face module
gets a private trait with the check registration, the event decoding and
the per-claim dispatch, which its own `new`, event poll and `dispatch`
call. No public item changes.

Surface: generated-crate (private code only).

Co-Authored-By: Claude Opus 5.5 <noreply@anthropic.com>
EOF
```

---

### Task 5: The consumer side of a nested member

**Files:**

- Modify: `crates/ridl-backend-rust/src/face.rs` (`one_interface` :281-524
  collects the `NestedSlot`s; `client` gets the views and the `RefCell`;
  `event_enum` :1222-1246 gets the variants; `emits_module` :1061-1077 counts a
  nested member whose target has a signal, an event or a call)
- Modify: `crates/ridl-backend-rust/src/face/poll.rs` and `futures.rs` (event
  routing by number; `NextEvent` waits on every instance number)
- Modify: `crates/ridl-backend-rust/src/face/blocking.rs` (the blocking client's
  accessors)
- Modify: `crates/ridl-backend-rust/src/descriptors.rs:277-300` (`NESTED` in the
  `Interface` impl) and `:339-406` (`sizes_table` maxima)
- Modify: `crates/ridl-backend-rust/src/claims.rs:245-320` (the accessor
  methods, the associated count constants and the `Event` variants are claimed)
- Modify: `crates/ridl-backend-rust/src/docs.rs` (a `DocParts` for a
  `NestedSlot`)
- Modify: `crates/ridl-rt/src/contract.rs:243-247` (rustdoc of the two maxima:
  they include the nested interfaces' payloads; no API change)
- Create: `crates/ridl-backend-rust/tests/fixtures/nested_face.ridl`,
  `crates/ridl-backend-rust/tests/generated/nested_face.rs`,
  `crates/ridl-backend-rust/tests/nested_face.rs`
- Modify: `crates/ridl-backend-rust/tests/interaction_face_regeneration.rs` (a
  `nested_face` case)
- Test: `crates/ridl-backend-rust/tests/face_generation.rs`,
  `crates/ridl-backend-rust/tests/name_collision_claims.rs`

**Interfaces:**

- Consumes: `v1::NestedSlot` (Task 1); `NestedInstance`, `NESTED`, `Borrowed`,
  `ReadError::Borrowed` (Task 3); `iface`, `__ridl_view`, `__RidlFace` (Task 4).
- Produces, for `slots : [Widget; 5]` and `slot0 : Widget` of `Screen` (paths to
  the nested module and type are absolute, built with `crate::package_prefix`
  from `NestedTarget.package` and `ident(&target.name.snake)`, so the same
  tokens work in `blocking`):
  - `impl Interface for Screen { const NESTED: &'static [NestedInstance] = &[
    NestedInstance::new(InterfaceNo(n), "<catalog_name>", <Widget as
    Interface>::MEMBERS), … ]; }`,
    in the (number, name) order of the catalog rows (Task 2), so one member's
    instances need not be next to each other in `NESTED`.
  - On `Client<P>`: `pub const SLOTS: usize = 5;`,
    `pub fn slots(&self, index: usize) -> Option<widget::Client<Borrowed<'_, P>>>`
    (`None` when `index >= Self::SLOTS`, checked before `ROWS` is indexed),
    `pub fn slot0(&self) -> widget::Client<Borrowed<'_, P>>`. An accessor exists
    only when the nested interface has a signal, an event or a call.
  - `Client<P>`'s port bounds are the union of its own and those of each nested
    interface (as `client_bounds` computes them from the target's kinds); its
    port field is `RefCell<P>` when it has an accessor.
  - `Event` gains `Slots(usize, widget::Event)` and `Slot0(widget::Event)` for a
    nested interface that has an event.
  - `blocking::Client<P>` gets the same accessors, returning
    `widget::blocking::Client<Borrowed<'_, P>>` with the outer client's timeout
    when the nested interface has an event or a call, else the async view.
  - Outer `Sizes<E>`: `MAX_BUFFER_SIZE` and `EVENT_SOURCE_BUFFER_SIZE` take
    `<Widget as Sizes<E>>::…` into their maximum.

The fixture:

```ridl
package face.nested

/// A level.
type Level : integer [0..100]

/// Three levels, larger than any `Screen` payload.
struct Pair {
  a : Level
  b : Level
  c : Level
}

/// One widget of a screen.
interface Widget {
  signal level : Level @10ms
  event moved : Pair @[100ms..1s]
  command setLevel(level: Level) @[..50ms]
  query read(at: Level): Pair @[..200ms]
}

/// A screen with five indexed widgets and one named widget.
interface Screen {
  signal brightness : Level @10ms
  event dimmed : Level @[100ms..1s]
  slots : [Widget; 5]
  slot0 : Widget
}
```

Adjust the syntax to what `ridl check` accepts (doc comments, `@` timings) and
generate with FlatBuffers and proto3, as `interaction_face_regeneration.rs`
does.

- [ ] **Step 1: Add the fixture and a regeneration case; emit nothing for the
      nested slot yet**

The generated `nested_face.rs` holds `Widget`'s and `Screen`'s faces without
accessors. `tests/nested_face.rs` `include!`s it and holds one passing smoke
test (`Screen::NUMBER != Widget::NUMBER`).

Run: `cargo test -p ridl-backend-rust --test nested_face` Expected: PASS.

- [ ] **Step 2: Write the failing generation tests**

In `face_generation.rs`, over the generated source text of the fixture:

```rust
#[test]
fn a_nested_member_gets_an_accessor_on_the_client() {
    let src = nested_face_source();
    assert!(src.contains("pub const SLOTS: usize = 5"));
    assert!(src.contains("pub fn slots(&self, index: usize)"));
    assert!(src.contains("pub fn slot0(&self)"));
}

#[test]
fn the_screen_descriptor_lists_its_instances() {
    // the six names, in (number, name) order of their instance numbers
    let listed = nested_instances(&nested_face_source()); // (number, name)
    let mut sorted = listed.clone();
    sorted.sort();
    assert_eq!(listed, sorted);
    let names: BTreeSet<_> = listed.iter().map(|(_, n)| n.as_str()).collect();
    assert_eq!(names, BTreeSet::from(["Screen.slots.0", "Screen.slots.1",
        "Screen.slots.2", "Screen.slots.3", "Screen.slots.4", "Screen.slot0"]));
}

#[test]
fn outer_buffers_hold_the_largest_nested_payload() {
    // the Sizes impls of Screen name <…Widget as Sizes<…>>::MAX_BUFFER_SIZE and
    // ::EVENT_SOURCE_BUFFER_SIZE inside their maxima
}
```

In `name_collision_claims.rs`:

```rust
#[test]
fn a_nested_member_and_an_event_with_one_pascal_name_are_refused() {
    // `slot_0 : Widget` beside `event slot0 : Level`: GenerateError names
    // `Slot0` and both sources
}
```

In `nested_face.rs`, after the stub accessors return the outer's own number
(Step 3), over `ridl_loopback::Loopback` and `<Screen as Interface>::CATALOG`:

```rust
#[test]
fn a_view_reads_the_signal_of_its_instance() {
    // raw writer: set (NESTED[2].number, level) = 30, (NESTED[0].number,
    // level) = 10, commit; screen.slots(2).unwrap().level() reads 30 and
    // screen.slots(0).unwrap().level() reads 10, with both views alive
}

#[test]
fn a_view_calls_under_its_instance_number() {
    // raw handler serves NESTED[2].number ordinal of setLevel; a view's
    // set_level is claimed with claim.iface == NESTED[2].number
}

#[test]
fn an_instance_event_reaches_the_outer_event_enum() {
    // view slots(2) subscribes `moved`; raw sink raises `moved` under
    // NESTED[2].number and `dimmed` under Screen's number; the outer client's
    // next_event yields Event::Slots(2, widget::Event::Moved(_)) then
    // Event::Dimmed(_)
}

#[test]
fn a_view_takes_no_event() {
    // one occurrence raised under NESTED[0].number; slots(0)'s next_event is
    // Err(ReadError::Borrowed); the outer's next_event then yields
    // Event::Slots(0, _)
}

#[test]
fn an_index_past_the_count_is_none() {
    assert!(screen.slots(5).is_none());
    assert!(screen.slots(usize::MAX).is_none());
}

#[test]
fn next_event_waits_on_every_instance_number() {
    // over RecordingPorts: one poll of next_event logs Interest::Event for
    // Screen's number and for each of the six instance numbers
}
```

- [ ] **Step 3: Add the accessors and the `Event` variants as stubs**

The accessors exist and return views under the outer's own number; the event
poll does not route nested occurrences yet; `NESTED` is emitted.

Run:
`cargo test -p ridl-backend-rust --test nested_face && cargo test -p
ridl-backend-rust --test face_generation nested`
Expected: FAIL on assertions — the reads return the outer's values, the claim
carries the outer number, the event is `UnknownInteraction`, `Sizes` names no
nested maximum, and the wake log holds one number.

- [ ] **Step 4: Implement the views, the routing, the maxima and the claims**

The accessor reads `<Screen as Interface>::NESTED[ROWS[index]].number`, where
`ROWS: [usize; N]` is a generated literal of the member's rows in `NESTED` in
index order (the emitter knows the sorted order; the rows are not contiguous in
general), and calls
`widget::Client::__ridl_view(Borrowed::new(&self.port), number)`. The outer
`Bind::new` calls `<Widget as widget::__RidlFace<P::Encoding>>::register_checks`
for each instance number of a nested interface with a signal; its `where` clause
names `Widget: widget::__RidlFace<P::Encoding>` once per nested interface. The
outer event poll matches the occurrence's number against its own and each
instance's, and decodes through `decode_event`.

- [ ] **Step 5: Regenerate and run the tests**

Run:
`RIDL_UPDATE_GENERATED=1 cargo test -p ridl-backend-rust --test
interaction_face_regeneration && cargo test -p ridl-backend-rust && cargo xtask
freeze check`
Expected: PASS; no file under `freeze/` changes.

**Done when:** a client reads, calls and subscribes on `slots[2]` and `slots[0]`
with both views alive and no value of one reaching the other; an instance's
occurrence reaches the outer `Event` with its index, and a view takes none; the
event wait covers every instance number; the outer buffers hold the nested
payloads; an index past the count is `None`.

- [ ] **Step 6: Commit**

```bash
git add crates/ridl-backend-rust crates/ridl-rt/src/contract.rs
git commit -F - <<'EOF'
feat(ridl-backend-rust): reach a nested interface instance from a client

The outer `Client` and blocking client get one accessor per nested
member, which returns a view of the nested face over a borrowed port
with the instance's number. The outer `Event` gets one variant per
nested member, the event poll routes an occurrence by its number, and
the outer size table covers the nested payloads. The `Interface` impl
lists the instances in `NESTED`.

Co-Authored-By: Claude Opus 5.5 <noreply@anthropic.com>
EOF
```

---

### Task 6: The provider side, RIDL-168, and `--emit rust`

**Files:**

- Modify: `crates/ridl-backend-rust/src/face.rs` (`publisher` :1252-1430 gets
  the views and the `RefCell`; `provider` :1432 gets the associated types and
  accessors)
- Modify: `crates/ridl-backend-rust/src/face/dispatch.rs` (route an instance's
  claim), `face/serve.rs:342-352` (serve each instance number) and `:413-416`
  (wait on each), `face/blocking.rs` (blocking `serve` of an outer with only
  nested calls)
- Modify: `crates/ridl-backend-rust/src/claims.rs` (the `Provider` associated
  types and methods of nested members)
- Modify: `crates/ridl-backend-rust/src/lib.rs:243-305` (an outer whose nested
  interface of the same package was skipped is refused with a `GenerateError`
  that names the member and the target)
- Modify: `crates/ridl-core/src/diag.rs` (RIDL-168 after RIDL-167),
  `crates/ridlc/src/design_lints/nested.rs` (`nested_stream_refusals`),
  `crates/ridlc/src/lib.rs` (`Emit::Rust` accepts nested members; RIDL-168 runs
  when the emits include `rust`)
- Modify: `crates/ridlc/tests/corpus.rs:570` (`RIDL-168`, `Elsewhere`)
- Create: `crates/ridl/tests/fixtures/nested-members/streamed/` (`ridl.toml`,
  `screen.ridl`: `Widget` with `query feed(n: Level): <Level>` and
  `command
  put(data: <bytes>)`, nested by `Screen`)
- Test: `crates/ridl-backend-rust/tests/nested_face.rs`,
  `crates/ridl/tests/nested_refusal.rs`, `crates/ridlc/tests/rust_crate_emit.rs`
- Regenerate: `crates/ridl-backend-rust/tests/generated/nested_face.rs`,
  `freeze/diagnostics.txt`

**Interfaces:**

- Consumes: Tasks 1 to 5.
- Produces:
  - On `Publisher<W>`: `pub const SLOTS: usize`,
    `pub fn slots(&self, index:
    usize) -> Option<widget::Publisher<Borrowed<'_, W>>>`,
    `pub fn slot0(&self)
    -> widget::Publisher<Borrowed<'_, W>>`, for a
    nested interface with a signal or an event; the field is `RefCell<W>` then.
  - On `Provider`, for a nested interface with a command or a query:
    `type Slots: widget::Provider; fn slots(&mut self, index: usize) -> &mut
    Self::Slots;`
    and
    `type Slot0: widget::Provider; fn slot0(&mut self) -> &mut
    Self::Slot0;`.
    The dispatch calls `slots` only with an index below the count.
  - `serve` registers its own calls under `NUMBER` when it has any, and each
    instance number with the nested interface's call ordinals (from
    `NestedTarget.members`); `Serve::poll` registers `Interest::Claim` for each.
  - `dispatch` settles a claim whose number is an instance's through
    `<Widget as widget::__RidlFace<H::Encoding>>::dispatch_claim(h,
    p.slots(index), &claim, buf)`;
    a number that is neither its own nor an instance's settles
    `UnknownInteraction`, as today.
  - `DiagCode::RIDL_168`,
    `"stream member or upload of a nested interface is not
    generated yet"`;
    message:
    `` `<Target>.<member>` is a stream member (or an
    upload) of `<Target>`, which `<Outer>.<nested member>` nests, and stream
    members and uploads of a nested interface are not generated yet, so this
    build wrote nothing (driftsys/ridl#1516) ``,
    at the stream member.

- [ ] **Step 1: Add the `Provider` accessors and the `Publisher` views as
      stubs**

The `Provider` items exist; `dispatch` still settles an instance's claim
`UnknownInteraction`; `serve` registers the own number only; the publisher views
send under the outer number. Regenerate the fixture.

Run: `cargo test -p ridl-backend-rust --test nested_face` Expected: PASS (the
Task 5 tests).

- [ ] **Step 2: Write the failing round trip tests**

In `nested_face.rs`, the provider implements `screen::Provider` with five
`WidgetImpl`s and one more for `slot0`; each `WidgetImpl` records the levels it
is given and answers `read` with a `Pair` built from its own index:

```rust
#[test]
fn a_command_and_a_query_reach_the_instance_they_name() {
    // client: slots(2).set_level(30), slots(0).set_level(10), slot0().set_level(5);
    // serve until settled; provider.slots[2].levels == [30], [0] == [10],
    // slot0.levels == [5], every other instance empty;
    // slots(2).read(1) resolves to Pair built from index 2
}

#[test]
fn two_views_call_at_the_same_time() {
    // futures of slots(2).read(1) and slots(0).read(1) are both alive and
    // polled in turn while serve runs: each resolves to its own Pair
}

#[test]
fn a_signal_and_an_event_of_an_instance_reach_only_that_instance() {
    // publisher.slots(2).level(30), slots(0).level(10), commit; raise moved on
    // slots(2): client views read 30 and 10; outer next_event yields
    // Event::Slots(2, Moved(_)) and nothing for index 0
}

#[test]
fn serve_waits_on_every_instance_number() {
    // over a recording handler: one poll of serve logs Interest::Claim for
    // Screen's number and for each instance number, and h.serve was called
    // once per instance number with Widget's call ordinals
}

#[test]
fn a_claim_for_no_known_number_is_unknown() {
    // raw caller sends to InterfaceNo(999): settled UnknownInteraction
}
```

In `crates/ridl/tests/nested_refusal.rs`, remove `rust` from the refused loop of
`a_deployment_follows_the_ir_rule` (its fixture's service lists `Widget` only,
so `--emit rust` now builds; `deployment` stays refused), extend
`an_allowed_emit_beside_a_refused_one_writes_nothing` to pair each `REFUSED`
emit with `rust` as well as with `codegen-model` (design §7), and add:

```rust
#[test]
fn build_writes_rust_for_a_nested_unit() {
    // `--emit rust` of fixture("unit"): exit 0; the written source contains
    // "pub fn slots(&self, index: usize)" and "const NESTED"
}

#[test]
fn ridl_168_refuses_each_stream_member_of_a_nested_interface() {
    // `--emit rust` of fixture("streamed"): exit 1; stderr has RIDL-168 twice,
    // names `feed` and `put`, names `Widget` and driftsys/ridl#1516; holds_nothing
}

#[test]
fn ridl_168_is_not_raised_for_the_catalog() {
    // `--emit catalog` of fixture("streamed"): exit 0
}
```

Remove `rust` from `REFUSED`.

- [ ] **Step 3: Run them to verify they fail**

Run:
`cargo test -p ridl-backend-rust --test nested_face && cargo test -p ridl
--test nested_refusal`
Expected: FAIL on assertions — claims settle `UnknownInteraction`, the wake and
serve logs hold one number, `--emit rust` exits 1 with RIDL-167, and RIDL-168 is
not raised (mint the code first, with no emitter, so the test compiles).

- [ ] **Step 4: Implement the routing, the views, RIDL-168 and the `rust` emit**

`nested_stream_refusals(packages, sites)` resolves each nested member's target
among `packages` and reports each of the target's interactions that has a stream
parameter or a stream reply, once per target member however many members nest
it. In `run_build`, RIDL-167 runs first; RIDL-168 runs when `rust` is among the
emits and RIDL-167 found nothing. Add `RIDL-168` to `RIDL_PROFILE_CODES` as
`Elsewhere` with the fixture `crates/ridl/tests/nested_refusal.rs`.

- [ ] **Step 5: Regenerate and run the tests and the freeze check**

Run:
`RIDL_UPDATE_GENERATED=1 cargo test -p ridl-backend-rust --test
interaction_face_regeneration && cargo test -p ridl-backend-rust && cargo test
-p ridl --test nested_refusal && cargo test -p ridlc && cargo test -p ridl-core
&& cargo xtask freeze update && cargo xtask freeze check`
Expected: PASS; `freeze/diagnostics.txt` gains `RIDL-168 error`.

**Done when:** over the loopback, a command, a query, a signal and an event of
`slots[2]` and of `slots[0]` reach only their instance with both views open;
`serve` serves and waits on every instance number; `ridl build --emit rust` of a
nested unit writes the crate; a stream member or an upload of a nested interface
is refused with RIDL-168 for `rust` and not for `catalog`.

- [ ] **Step 6: Commit**

```bash
git add crates freeze/diagnostics.txt
git commit -F - <<'EOF'
feat(ridl-backend-rust): serve nested interface instances

The outer `Provider` gets one accessor per nested member, which returns
the provider of the nested interface, and `serve` and `dispatch` route a
claim to it by the instance's number. The outer `Publisher` gets one
accessor per nested member. `ridl build --emit rust` accepts a unit that
holds a nested member, and refuses a stream member or an upload of a
nested interface with RIDL-168 until driftsys/ridl#1516.

Surface: diagnostics (RIDL-168 added).

Co-Authored-By: Claude Opus 5.5 <noreply@anthropic.com>
EOF
```

---

### Task 7: The attach table, the rsdl lowering, and the nested corpus crate

**Files:**

- Modify: `crates/ridl-backend-rust/src/instances.rs:264-355` (`marker_items`:
  one `InterfaceUse::instance` row per instance; the outer row and its instance
  rows are ordered among themselves by (number, name), as the catalog rows are,
  so a table without nested members is unchanged; the instances are read from
  `attach.packages`)
- Modify: `crates/ridl-sem/src/rsdl/resolve.rs:92-113` (remove the refusal) and
  `crates/ridl-sem/src/rsdl/closure.rs:335-365` (remove `nests_members`, now
  unused)
- Modify: `crates/ridl-sem/src/rsdl/mod.rs:1899-1971` (the three tests now
  expect no RIDL-167)
- Modify: `crates/ridl/tests/nested_refusal.rs:207-240` (check, build and diff
  of the system fixture succeed; `deployment` stays refused)
- Modify: `crates/ridl-core/src/diag.rs` (RIDL-167 doc: no rsdl site),
  `crates/ridlc/tests/corpus.rs` (RIDL-167 reason: drop
  `check_refuses_a_system_whose_service_nests`)
- Create: `crates/ridlc/tests/corpus/nested-face/` (`ridl.toml` with
  `[backend.rust] encodings = ["flatbuffers", "proto3", "podbuf"]`,
  `screen.ridl` with Task 5's interfaces plus an inline
  `service Doors { left :
  Widget }`, `system.rsdl` with a component that
  offers `Screen` and one that requires it)
- Modify: `justfile` (`_cabin-generate` writes the crate to
  `examples/cabin/generated-nested`; `demo` gives it the gates of `lint_shapes`:
  clippy `-D warnings` with default features and with them off for
  `thumbv7em-none-eabihf`, edition 2021 and 2024, `i686` and `aarch64` checks,
  `cargo fmt --check`, `cargo doc` with the denied link lints; `compat-check`
  checks it as edition 2021 at the `rust-version` of
  `crates/ridl-rt/Cargo.toml`, as it checks the veh-cluster corpus crate,
  because `compat-check` holds no `lint_shapes` step; the comments above both
  recipes name the new crate), `examples/cabin/Cargo.toml` (member
  `generated-nested`, and its header comment), `examples/cabin/Cargo.lock`,
  `.gitignore` (`/examples/cabin/generated-nested/`, beside `generated-shapes`)
- Test: `crates/ridl-backend-rust/src/instances.rs` tests,
  `crates/ridl-backend-rust/tests/nested_face.rs`

**Interfaces:**

- Consumes: `InterfaceUse::instance` (Task 3), `NESTED` (Task 5), the provider
  side (Task 6).
- Produces: beside `InterfaceUse::of::<Screen>(Role::R)`, the rows
  `InterfaceUse::instance::<Screen>(&<Screen as Interface>::NESTED[k], Role::R)`
  for `k` in `0..NESTED.len()`, with the same role, the outer row placed among
  them by its number, so the rows of `Screen` are in (number, name) order.
  `Provides` and `Requires` impls are unchanged (one per outer interface).

- [ ] **Step 1: Write the failing attach and rsdl tests**

In `instances.rs` tests, beside `a_component_gets_a_marker_type_with_its_table`
(line 711), with an attach package whose `Screen` has `slots : [Widget; 2]`:

```rust
#[test]
fn a_component_lists_each_instance_in_number_order() {
    // Screen number 3, slots numbers 7 and 2 (the lock gave index 1 the lower
    // number): the rows read NESTED[0] (number 2), the outer row (3), then
    // NESTED[1] (7)
    let source = flat(&attached(/* provides Screen */));
    let outer = source.find("InterfaceUse::of::<crate::app::Screen>(::ridl_rt::attach::Role::Provided)").unwrap();
    let first = source.find("InterfaceUse::instance::<crate::app::Screen>(&<crate::app::Screen as ::ridl_rt::contract::Interface>::NESTED[0], ::ridl_rt::attach::Role::Provided)").unwrap();
    let second = source.find("NESTED[1]").unwrap();
    assert!(first < outer && outer < second);
    assert_eq!(source.matches("impl ::ridl_rt::attach::Provides<").count(), 1);
}
```

In `crates/ridl-sem/src/rsdl/mod.rs`, change the expectations at :1909-1913 to
`&[]`, at :1956 to `["RSDL-403"]` and at :1970 to `[]`, and rename the first
test `a_closure_service_that_nests_a_member_is_accepted`.

In `nested_face.rs`, the admission rule:

```rust
/// A port that admits only the interface numbers of an attach table, as a
/// runtime client may (design §2).
struct Admitted<P> { inner: P, listed: &'static [InterfaceUse] }
// Handler::serve and Caller::command/query refuse a number the table does not
// list (ServeError::NotOwner, SendError::Contract(Contract::UnknownInteraction));
// every other call forwards.

const TABLE: &[InterfaceUse] = &[
    InterfaceUse::of::<Screen>(Role::Both),
    InterfaceUse::instance::<Screen>(&<Screen as Interface>::NESTED[0], Role::Both),
    // ... one per instance, as instances.rs emits them
];

#[test]
fn a_port_that_admits_the_attach_table_serves_an_instance() {
    // client and serve over Admitted { listed: TABLE }: slots(2).set_level(30)
    // reaches provider.slots[2]
}

#[test]
fn a_port_that_admits_the_attach_table_refuses_an_unlisted_number() {
    // h.serve(InterfaceNo(999), ..) is Err(ServeError::NotOwner)
}
```

- [ ] **Step 2: Run them to verify they fail**

Run:
`cargo test -p ridl-backend-rust instance && cargo test -p ridl-sem
nest && cargo test -p ridl-backend-rust --test nested_face admits`
Expected: FAIL — no `instance` row in the table, and the rsdl tests still draw
RIDL-167. The two admission tests pass already, because `TABLE` is written by
hand; they pin the rule that the generated table must meet.

- [ ] **Step 3: Implement the rows and lift the rsdl refusal**

- [ ] **Step 4: Run the focused tests and the system fixture**

Run:
`cargo test -p ridl-backend-rust && cargo test -p ridl-sem && cargo test
-p ridl --test nested_refusal`
Expected: PASS; `ridl check`, `ridl build --emit rust` and `ridl diff` of the
`system` fixture exit 0, and `--emit deployment` exits 1 with RIDL-167.

- [ ] **Step 5: Add the corpus crate to the demo**

Create the corpus, wire `_cabin-generate`, `demo`, `compat-check` and
`examples/cabin/Cargo.toml`, then run once without `--locked` to update
`examples/cabin/Cargo.lock`.

Run: `just demo && just compat-check` Expected: PASS; the output names
`generated-nested` in each loop it joined.

**Done when:** the generated attach table lists each instance with the role of
its outer interface, in (number, name) order; a system whose service lists an
interface that nests is checked, diffed and built for `rust`; a port that admits
only the table's numbers serves an instance; the nested corpus crate passes
every gate of `lint_shapes`.

- [ ] **Step 6: Commit**

```bash
git add crates justfile .gitignore examples/cabin/Cargo.toml examples/cabin/Cargo.lock
git commit -F - <<'EOF'
feat(ridl-backend-rust): list nested interface instances in the attach table

A component's attach table lists each instance of a nested member with
the role of its outer interface, in the catalog's (number, name) order, so a runtime that admits only
the table's numbers serves an instance. The rsdl lowering accepts a
service that lists an interface with a nested member. `just demo` and
`just compat-check` build and lint a crate generated from the new
corpus `crates/ridlc/tests/corpus/nested-face`.

Co-Authored-By: Claude Opus 5.5 <noreply@anthropic.com>
EOF
```

---

### Task 8: Records and documents

**Files:**

- Create: `docs/decisions/ADR-0038-nested-members-rust-face.md`
- Modify: `docs/decisions/ADR-0037-nested-interface-members.md` (`## Status`; a
  dated amendment paragraph under decision 7 and under the Consequences bullets
  "A contract with a nested member cannot be built in this release", "The Rust
  face follows option C" and "Shipped documents state the limit")
- Modify: `docs/decisions/ADR-0021-ridl-rt-0.1-api-and-release.md` (amendment 24
  after decision 23 at line 1323; `## Status`)
- Modify: `docs/decisions/README.md` (entry for ADR-0038 after line 782;
  amendment notes on ADR-0037 and ADR-0021)
- Modify: `docs/book/nested-members.md` (replace the paragraph at lines 11-20
  with a section "What is generated" and link driftsys/ridl#1516 for streams)
- Modify: `docs/design/interaction-face.md` (a section "Nested members" before
  "What is provisional", line 1426)
- Modify: `docs/design/catalog-descriptor.md` ("What a catalog contains", line
  139: instance rows, `nested_in`, row order; "The catalog hash", line 230: the
  instances are covered by the outer interface's member)
- Modify: `docs/design/ridl-rt.md` ("The interaction descriptors", line 203:
  `NESTED`, `NestedInstance`, the size maxima; "The ports", line 731: `Borrowed`
  and `ReadError::Borrowed`; the attach paragraph: `InterfaceUse::instance`)
- Modify: `docs/specification/ridl-language-reference.md` (§14.1 near line 1728;
  §16.4 table: the RIDL-167 row at line 2165 and a new RIDL-168 row)
- Modify: `docs/specification/ridl-family-overview.md` (ADR inventory row after
  line 43; decision ledger row 46 at line 206, or a new row 47, as its footer
  says)
- Modify: `docs/technotes/walking-skeleton-architecture.md:186` (the attach
  table lists instance rows)
- Modify: `docs/ROADMAP.md` (the E2.14 paragraph at lines 1176-1178, the row at
  1187 and the note at 1190-1198: stage 1 of the Rust face landed; streams and
  uploads are driftsys/ridl#1516)
- Modify: `AGENTS.md` (ADR-0038 beside ADR-0037 in the list of records to read;
  the `just demo` and `just compat-check` entries name the nested corpus crate
  that Task 7 adds)

**Interfaces:**

- Consumes: the behaviour Tasks 1 to 7 built, each statement checked against the
  code.
- Produces: the records.

- [ ] **Step 1: Write ADR-0038**

Status `Accepted (<date of the merge>)`. Decisions, one per number: (1) the
refusal by emit, RIDL-167's narrowed scope and RIDL-168; (2) the `nested`
occupant of the codegen model; (3) one catalog row per instance with
`nested_in`, its order, and the unchanged hash; (4) the number held by value;
(5) views over `Borrowed` and a `RefCell`, and `ReadError::Borrowed`; (6) event
routing by number and the waits on every instance number; (7) the outer size
maxima; (8) provider composition and claim routing; (9) the attach table rows
and the rsdl lowering; (10) what stays refused, with the issues. "Alternatives
considered" copies design §4. Amends ADR-0037 decision 7 and ADR-0021. Record
the owner's rulings of 2026-12-10: the approved `ridl-descriptor` Rust API break
and the (number, name) order of the catalog rows.

- [ ] **Step 2: Amend ADR-0037 and ADR-0021, and update the index**

ADR-0037: paragraphs headed `**Amended <date> (ADR-0038).**`. ADR-0021 amendment
24: `NestedInstance`, `Interface::NESTED`, `InterfaceUse::instance`,
`port::Borrowed`, `ReadError::Borrowed`.

- [ ] **Step 3: Write the book, design, specification and technote changes**

The book chapter states as built: the accessors, the views and that they borrow
the outer face, the `Event` variants, the `Provider` composition, the catalog
rows, the attach rows, the refused emits and RIDL-168. A `` ```ridl `` fence in
`docs/book/` is compiled by `crates/ridl/tests/book_examples.rs`: give it a
`package` of its own and no `system`. `docs/design/interaction-face.md` adds
that a client or a publisher with a view holds its port in a `RefCell` and is
therefore not `Sync`.

- [ ] **Step 4: Update ROADMAP and AGENTS.md**

- [ ] **Step 5: Format and run the documentation gates**

Run:
`prim fmt docs AGENTS.md && just book-check && just link-check && just
doc-path-check && just story-id-check && cargo test -p ridl --test
book_examples`
Expected: each exits 0.

- [ ] **Step 6: Commit**

```bash
git add docs AGENTS.md
git commit -F - <<'EOF'
docs(adr): record the Rust face of nested members as ADR-0038

Add ADR-0038, amend ADR-0037 decision 7 and ADR-0021, and describe what
is generated for a nested member in the book, the interaction face, the
catalog descriptor, the runtime design, the ridl reference and the
roadmap.

Co-Authored-By: Claude Opus 5.5 <noreply@anthropic.com>
EOF
```

- [ ] **Step 7: Garden the working memory**

Before the pull request: run the `sdd-gardening` skill, which moves this plan
and `docs/wip/2026-12-01-nested-rust-face-design.md` to `docs/archive/` and
repairs the paths that cite them (`just doc-path-check`).
