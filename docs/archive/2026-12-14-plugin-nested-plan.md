# Nested members in the codegen request and plugins Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use
> superpowers:subagent-driven-development (recommended) or
> superpowers:executing-plans to implement this plan task-by-task. Steps use
> checkbox (`- [ ]`) syntax for tracking.

**Goal:** `ridl build --emit codegen-request` writes the request of a unit that
holds a nested interface member, and a codegen plugin whose `[backend.<name>]`
table sets `nested-members = true` receives that request. A plugin without the
key keeps the RIDL-167 refusal.

**Architecture:** No schema change: the request already carries the nested
member in its model (`InteractionSlot.nested`, ADR-0038 decision 2). The change
is a boolean key of the backend table in `ridl-core`, the refusal in `ridlc`
narrowed to plugins without the key, the reference plugins declared in the
corpus manifest, and the records.

**Tech Stack:** Rust (workspace toolchain pin), `ridl-core` manifest parser,
`ridlc` build entry point, the `ridlc-gen-model` and `ridlc-gen-rust` test
plugins, `xtask` freeze dump.

**Spec:**
[2026-12-14-plugin-nested-design.md](2026-12-14-plugin-nested-design.md).
Section numbers (§n) refer to it.

## Global Constraints

- No edit to any `.proto` file. `schema` stays `ridl.codegen.v1` (§5).
- The key is `nested-members`, boolean, default `false`, root manifest only
  (§3). A non-boolean value is MANI-015. The host never sends it as a
  `BackendOption`.
- `Emit::accepts_nested_members` changes for `Emit::CodegenRequest` only.
  `Emit::Deployment` stays refused (driftsys/ridl#1527).
- RIDL-167 keeps its code, severity and catalogue title. Only the plugin message
  changes, to the text in §4.
- The deployment section of the request is not changed (§2).
- Frozen surfaces: one added line in `freeze/manifest.txt`; no other dump
  changes (§6). Run `just freeze-check` after Task 1 and after Task 3.
- Prose (rustdoc, comments, commits, docs) is plain literal English. No story id
  in a shipped doc or in rustdoc (`just story-id-check`).
- Commit scopes from `.git-std.toml`: `ridl-core` (Task 1), `ridlc` (Task 2),
  `ridlc-gen-model` or `ridlc-gen-rust` (Task 3), `adr` and `docs` (Task 4).
- Implementers run the focused crate tests and clippy for the crate they touch;
  CI runs the full gate.

## Review Focus

1. A build with two plugins, the first with the key and the second without:
   RIDL-167 names the second, and nothing is written (Task 2).
2. The key on an in-tree emit's table changes nothing:
   `[backend.typescript]
   nested-members = true` with `--emit typescript` is
   still RIDL-167 (Task 2).
3. `backend_options` never carries `nested-members`, so the reference plugins,
   which refuse an unknown option key, still run (Task 2).
4. The `nested-face` parity is byte-equal for both reference plugins, and a copy
   of the corpus without the key is still refused and writes nothing (Task 3).
5. Every doc sentence that says `codegen-request` or "every codegen plugin" is
   refused for a nested member is updated or removed (Task 4).

### Task 1: The `nested-members` key of the backend table

**Files:**

- Modify: `crates/ridl-core/src/manifest.rs` (`BackendTable`, `KNOWN_KEYS`, the
  backend table parser, a `NESTED_MEMBERS_KEY` constant)
- Modify: `xtask/src/freeze/manifest.rs` (test list)
- Modify: `freeze/manifest.txt` (regenerated)

**Interfaces:**

```rust
pub const NESTED_MEMBERS_KEY: &str = "nested-members";

pub struct BackendTable {
    // existing fields ...
    /// The `nested-members` value: `true` declares that the codegen plugin of
    /// this name reads nested interface members. `false` for an absent key and
    /// for a value that is not a boolean, which is MANI-015.
    pub nested_members: bool,
}
```

`KNOWN_KEYS` gains `(NESTED_MEMBERS_KEY, "boolean", "codegen plugins only")` in
the backend section.

- [ ] Write the failing tests in `manifest.rs`'s test module:
  - `backend_table_reads_nested_members`:
    `[backend.kotlin]
    nested-members = true` parses to
    `nested_members == true` and no diagnostic.
  - `nested_members_defaults_to_false`: a table without the key parses to
    `false`.
  - `nested_members_that_is_not_a_boolean_is_mani_015`: `nested-members = "yes"`
    draws one MANI-015 and parses to `false`.
- [ ] Add to the xtask test list the line
      `"backend.*.nested-members boolean (codegen plugins only)"`.
- [ ] Run `cargo test -p ridl-core manifest` and see the three tests fail on the
      assertion, not on compilation (add the field with a `false` default
      first).
- [ ] Implement the parse, following `transcode`. Extend the MANI-015 message
      list to name `nested-members`.
- [ ] Run `cargo test -p ridl-core manifest` and `cargo test -p xtask freeze`:
      pass.
- [ ] Run `cargo xtask freeze update`, check that the only change in `freeze/`
      is the one added line in `manifest.txt`, then `just freeze-check`: pass.
- [ ] Commit: `feat(ridl-core): add the nested-members key of a backend table`.

### Task 2: Accept the codegen request and the declared plugins

**Files:**

- Modify: `crates/ridlc/src/lib.rs` (`Emit::accepts_nested_members`, the refusal
  at the build entry point, a `nested_backends` set beside `transcode_backends`)
- Modify: `crates/ridlc/src/design_lints/nested.rs` (`nested_refusals` takes
  what is refused and builds the plugin message of §4)
- Modify: `crates/ridl/tests/nested_refusal.rs`
- Modify: `crates/ridl/tests/fixtures/nested-members/unit/ridl.toml` only if a
  test needs a table (prefer a temporary copy written by the test)

**Interfaces:**

```rust
/// What a nested-member build refuses: an in-tree emit, or a plugin whose
/// table does not set `nested-members = true`.
pub(crate) enum Refused {
    Emit(String),
    Plugin { name: String, language: String },
}

pub(crate) fn nested_refusals(
    packages: &[&v2::Package],
    sites: &SiteIndex,
    refused: &Refused,
) -> Vec<Diagnostic>;
```

The refusal looks for the first refused emit as today, then
`resolved_plugins.iter().find(|plugin| !nested_backends.contains(&plugin.language))`.

- [ ] Write the failing tests in `crates/ridl/tests/nested_refusal.rs`:
  - Remove `"codegen-request"` from `REFUSED`.
  - `build_writes_the_codegen_request_of_a_nested_unit`:
    `--emit
    codegen-request` on the `unit` fixture exits 0; the JSON holds
    `"schema": "ridl.codegen.v1"`, `"nested"` and the catalog name of each
    instance (`catalogName` of `...slots.0` to the last index).
  - `build_refuses_a_plugin_whose_table_does_not_declare_nested_members`:
    `--plugin probe=<temp dir>/ridlc-gen-probe` (the path need not exist; the
    refusal comes before the plugin runs) exits 1; stderr holds `RIDL-167`,
    `` `ridlc-gen-probe` ``, `[backend.probe]`, `nested-members = true`,
    `screen.ridl:11`; the output directory holds nothing.
  - `the_refusal_names_the_first_plugin_without_the_key`: a temporary copy of
    the fixture whose root manifest has `[backend.a] nested-members = true`,
    built with `--plugin a=<path> --plugin b=<path>`: stderr names
    `` `ridlc-gen-b` `` and not `` `ridlc-gen-a` ``.
  - `the_key_does_not_admit_an_in_tree_emit`: a copy with
    `[backend.typescript] nested-members = true`, `--emit typescript`: still
    RIDL-167 naming `` `typescript` ``.
- [ ] Write the failing unit test in `crates/ridlc/src/lib.rs`:
      `backend_options_never_carries_nested_members`: a table with
      `nested-members = true` yields options with no key `nested-members`.
- [ ] Update the assertion in `crates/ridlc/tests/corpus.rs` (line near the
      `"RIDL-167"` entry) only if it lists `codegen-request` as refused.
- [ ] Run `cargo test -p ridl-cli --test nested_refusal` and
      `cargo test -p ridlc backend_options`: the new tests fail on assertions.
- [ ] Implement. Update the doc comment of `accepts_nested_members` and the
      comment at the refusal site.
- [ ] Run `cargo test -p ridl-cli --test nested_refusal`, `cargo test -p ridlc`
      and `cargo clippy -p ridlc -p ridl-cli --all-targets -- -D warnings`:
      pass.
- [ ] Commit:
      `feat(ridlc): send nested members to the codegen request and to
  declared plugins`.

### Task 3: The reference plugins read nested members

**Files:**

- Modify: `crates/ridlc/tests/corpus/nested-face/ridl.toml`
- Modify: `crates/ridlc-gen-model/tests/parity.rs`
- Modify: `crates/ridlc-gen-rust/tests/parity.rs`
- Modify: `crates/ridlc-gen-rust/src/main.rs` (the streamed guard)
- Create: `crates/ridlc-gen-rust/tests/nested_stream.rs`

**Interfaces:** the corpus manifest becomes:

```toml
[backend.rust]
encodings = ["flatbuffers", "proto3", "podbuf"]
nested-members = true

[backend.model]
nested-members = true
```

`ridlc-gen-rust`'s `main` checks, before `Backend.generate`, every
`InteractionSlot.nested` of every interface of the model; for a
`NestedTargetMember` with `streamed` set it answers no file and one error
diagnostic:
`` `<Interface>.<member>` nests `<reference>`, whose member at ordinal <n> is a
stream member or an upload, which the Rust face of a nested member does not
generate yet (driftsys/ridl#1516) ``.

- [ ] Write the failing tests:
  - In both parity tests, delete the `nested-face` special case so the entry is
    compared like every other (equal error state, equal messages, byte-equal
    files).
  - In both parity tests,
    `a_plugin_without_the_key_is_refused_for_a_nested_unit`: copy `nested-face`
    to a temp dir, remove the `nested-members` lines from its manifest, build
    with the plugin: a RIDL-167 diagnostic, and the output directory holds
    nothing.
  - `nested_stream.rs`, `a_nested_target_with_a_streamed_member_is_refused`:
    write a `CodegenRequest` built in the test (one interface, one `NestedSlot`
    whose target has a member with `streamed: true`) as JSON to
    `CARGO_BIN_EXE_ridlc-gen-rust`; the response has no file and one error
    diagnostic that contains `driftsys/ridl#1516` and the member name.
- [ ] Run `cargo test -p ridlc-gen-model --test parity` and
      `cargo test -p ridlc-gen-rust`: the parity tests fail with RIDL-167
      (manifest not yet changed) and the stream test fails on the missing
      diagnostic.
- [ ] Change the corpus manifest and add the guard.
- [ ] Run the same two commands: pass. Run `just demo` locally only if the
      corpus manifest change touches what it generates; otherwise CI runs it.
- [ ] Run `just freeze-check`: pass, with no new dump change.
- [ ] Commit:
      `test(ridlc-gen-rust): compare the nested-face corpus through both
  reference plugins`
      (scope per the crate changed most; split into two commits if the guard is
      reviewed apart).

### Task 4: The records

**Files:**

- Modify: `docs/decisions/ADR-0038-nested-members-rust-face.md` (dated amendment
  to the Status and to decisions 1, 2 and 10; Documents amended rows)
- Modify: `docs/decisions/README.md` (the ADR-0038 entry)
- Modify: `docs/specification/ridl-language-reference.md` (§14.1, the RIDL-167
  row of §16.4)
- Modify: `docs/specification/ridl-family-overview.md` (the MANI-015 row, the
  ADR-0038 ledger rows)
- Modify: `docs/book/codegen-plugins.md`, `docs/book/nested-members.md`,
  `docs/book/cli-reference.md`
- Modify: `docs/design/codegen-plugins.md` (§2 options paragraph, §5 known limit
  of `ridlc-gen-rust`, a nested-members subsection)
- Modify: `crates/ridl-core/src/diag.rs` (RIDL-167 doc comment)

- [ ] Grep for every statement this change makes false:
      `grep -rn "codegen-request\|codegen plugin" docs crates --include=*.md --include=*.rs | grep -i "nested\|167"`
      and the same for "every codegen plugin". Update each hit outside
      `docs/archive/` and `docs/wip/`.
- [ ] Write the ADR-0038 amendment from §3 to §6 of the design: the key, the
      plugin message, no schema change and why (IR specification §6 and §7), the
      manifest freeze line, the unchanged deployment section.
- [ ] Book `codegen-plugins.md`: in "Running a plugin" the key; under "What the
      request carries" a "Nested members" section with the table of §2; remove
      nothing from "What is not available yet" unless it names nested members.
- [ ] Run `prim fmt` on every changed Markdown file, then `just link-check`,
      `just doc-path-check`, `just story-id-check` and `just book-check`: pass.
- [ ] Commit: `docs(adr): amend ADR-0038 for nested members in codegen plugins`.

## Self-review notes

- The design's §2 table is checked against the code in Task 2's
  `build_writes_the_codegen_request_of_a_nested_unit` (catalog names) and in
  Task 3's parity (the Rust face generated from the request alone).
- The owner's open question (§ "Open question for the owner" of the design) does
  not block Tasks 1 to 3 only if the answer is the manifest table; a
  plugin-shipped file would replace Task 1.
