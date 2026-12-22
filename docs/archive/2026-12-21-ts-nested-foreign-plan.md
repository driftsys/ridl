# TypeScript nested interface of another package Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use
> superpowers:subagent-driven-development (recommended) or
> superpowers:executing-plans to implement this plan task-by-task. Steps use
> checkbox (`- [ ]`) syntax for tracking.

**Goal:** `ridl build --emit typescript` generates a nested member whose
interface another package of the unit declares.

**Architecture:** Every codec module exports the view factory of each client
class. The codec emitter gets the models of the other packages, resolves a
nested interface of another package in its own model with the existing rules,
and names what it needs through that package's `<alias>_codec` import. RIDL-168
remains for a package that gets no codec module.

**Tech Stack:** Rust (`ridl-backend-ts`, `ridlc`), generated TypeScript checked
with Deno and `flatc`.

**Spec:** `docs/wip/2026-12-21-ts-nested-foreign-design.md`

## Global Constraints

- The codegen protocol (`crates/ridl-ir/proto/ridl/codegen/v1/`) does not
  change.
- The constructor of a client class stays private. The factory keeps the name
  `new<Name>ClientView`, and its doc comment carries `@internal`.
- The output for a package without a nested interface of another package changes
  only in the `export` and the doc comment of the factory.
- A stream member or an upload of a nested interface stays refused for
  TypeScript (driftsys/ridl#1552). A nested member of an inline service body
  still writes nothing (driftsys/ridl#1486).
- No story ids, plan names or idioms in source, docs or commit messages.
- Before each commit: `cargo fmt --all`,
  `cargo clippy -p <crate> --all-targets -- -D warnings`, the named tests, and
  `cargo test -p xtask` (it counts `.interfaces` reads per file). Use
  `CARGO_INCREMENTAL=0`. Never use `git stash`.
- Commit trailer: `Co-Authored-By: Claude Code <noreply@anthropic.com>`

## Review Focus

- One outer interface nests `Widget` of its own package and `Widget` of another:
  each member gets its own class, table and event type (Task 1).
- The two packages give the same number to different interfaces: the facts of
  one are not read for the other (Task 1).
- A nested interface of another package with `fixed` members only: a table
  entry, no accessor (Task 1).
- The other package declares interfaces but no payload type: RIDL-168 at the
  member, not a broken import (Task 2).
- `--emit typescript` without the codec option: the build succeeds, because no
  codec module is written (Task 2).

---

### Task 1: The backend generates the member

**Files:**

- Modify: `crates/ridl-backend-ts/src/codec.rs` (`generate_codec_with` 122,
  `discover_nested` 584, `has_own_items` 648, `accessors` 662, `own_ports` 690,
  `view_targets` 704, `check_names` 803, factory 1745, imports 1819,
  `nested_target` 3136, table entry 3216, client 3385-3694, `onEvent` 3823,
  `$table_` captures 3999, `signalChecks` 4025, module doc 44-70)
- Modify: `crates/ridl-backend-ts/src/contract.rs`,
  `crates/ridl-backend-ts/src/lib.rs`
- Test: `crates/ridl-backend-ts/tests/codec.rs` (4080 and 4454 hold the refusal
  tests), snapshot `codec__nested.snap` and a new one

**Interfaces:**

- Produces:

```rust
/// Another package of the build, for a nested interface it declares.
pub struct OtherPackage<'a> {
    pub model: &'a v1::Model,
    pub package: &'a v2::Package,
}

pub fn generate_codec_with(
    model: &v1::Model,
    package: &v2::Package,
    others: &[OtherPackage<'_>],
    artifact_base: &str,
) -> Result<Option<GeneratedTs>, GenerateError>;

/// Whether the package `model` describes gets a codec module.
pub fn has_codec_module(model: &v1::Model, package: &v2::Package) -> Result<bool, GenerateError>;
```

- `generate_codec` keeps its signature and still refuses a nested interface of
  another package; its message names `generate_codec_with`.
- `Backend::generate` lowers each package of `self.raw.others` with
  `codegen::lower`, over the scope of all packages of the build, and only when
  the codec option is on.

- [ ] **Step 1: Write the failing tests** in `tests/codec.rs`, from two
      packages: `nested.demo` with
      `Screen { slots : [other.parts.Widget; 2]  slot0 : other.parts.Widget }`,
      and `other.parts` with a `Widget` that has a signal, an event, a command
      and a query:
  - `a_nested_interface_of_another_package_is_generated`: snapshot of the outer
    module. Also assert that it contains
    `import * as other_parts_codec from "./other.parts.codec.js"`,
    `table: other_parts_codec.Widget`, `other_parts_codec.newWidgetClientView(`,
    `slots(index: number): other_parts_codec.WidgetClient | undefined` and
    `inner: other_parts_codec.WidgetEvent`.
  - `each_view_factory_is_exported`: the module of `other.parts` contains
    `export let newWidgetClientView` and `@internal`.
  - `two_nested_interfaces_with_one_name_stay_apart`: `Screen` also nests a
    `Widget` of its own package, with one different signal. Each accessor has
    its own class, and `signalChecks` lists the right signal for each.
  - `equal_interface_numbers_of_two_packages_do_not_mix`: `Screen` and the other
    `Widget` have the same number and different members. `Screen` gets no method
    of `Widget`.
  - `a_foreign_nested_interface_of_fixed_members_has_no_accessor`.
  - `a_nested_interface_in_a_package_without_a_codec_module_is_refused`: the
    message names the member and the package, and says that the package gets no
    codec module.
- [ ] **Step 2:** `cargo test -p ridl-backend-ts --test codec`. Expected: the
      new tests do not compile, because `OtherPackage` is missing.
- [ ] **Step 3: Implement.**
  - Build one `Codec` per other package and ask that value for the facts of its
    interfaces. The maps of `Codec` are keyed by interface number, so facts of
    two packages must never share one map.
  - `NestedMember` records the package of its target. Key `view_targets` by
    package and name.
  - One helper gives the spelling of a name of the nested interface: bare for
    the own package, `<alias>_codec.<name>` otherwise. A read of the other table
    inside a function body goes through a module-level capture
    `const $table_<alias>_<Name> = <alias>_codec.<Name>;`.
  - A nested target adds its package to the codec imports, to `codec_imports`
    and to `check_names`.
- [ ] **Step 4:** Replace the two refusal tests (4080 and 4454) with the tests
      above and with one that keeps `generate_codec`'s refusal. Accept the
      snapshots after reading them. Run `cargo test -p ridl-backend-ts` and
      `cargo build -p ridlc`. Expected: pass.
- [ ] **Step 5: Commit**
      `feat(ridl-backend-ts): generate a nested interface of another package`

### Task 2: The refusal in `ridlc`, a two-package fixture and the docs

**Files:**

- Modify: `crates/ridlc/src/design_lints/nested.rs` (`nested_package_refusals`,
  212), `crates/ridlc/src/lib.rs` (about 1771), `crates/ridl-core/src/diag.rs`
  (RIDL-168, about 1008)
- Modify: `crates/ridl/tests/nested_refusal.rs` (392, 421, 470, 1131,
  1185, 1245)
- Create: `crates/ridl/tests/fixtures/nested-members/no-codec-module/`,
  `crates/ridl-backend-ts/tests/fixtures/codec-nested-foreign/` (`ridl.toml`,
  `screen.ridl`, `parts/widget.ridl`, `deno.json`, `foreign_test.ts`, and
  `interfaces.lock` if the build asks for it)
- Modify: `justfile` (`_codec-ts-check`, a block after `nested-internal`, with
  `flatc` run on the `.fbs` of each package)
- Docs: `docs/design/ts-codec-table.md` (about 360 and 789),
  `docs/book/nested-members.md` (about 269 and 334),
  `docs/specification/ridl-language-reference.md` (about 2195),
  `docs/decisions/README.md`; dated amendments to ADR-0037 and ADR-0038

**Interfaces:**

- Consumes: `ridl_backend_ts::has_codec_module`.
- `nested_package_refusals` is called only when `Emit::TypeScript` is requested
  and its codec option is on, and refuses only a nested interface whose package
  has no codec module.

- [ ] **Step 1: Change the tests first** in `nested_refusal.rs`: the
      `other-package` fixture builds with exit code 0 for `--emit typescript`,
      with and without the codec option, and writes `app.codec.ts` and
      `app.parts.codec.ts` with it. The `no-codec-module` fixture nests an
      interface whose package has one `fixed` member and no payload type: with
      the codec option it draws one RIDL-168 at the member and writes nothing;
      without the option it exits 0. If a `fixed` member always brings a payload
      type, report it: the refusal may then be unreachable.
- [ ] **Step 2:** `cargo test -p ridl-cli --test nested_refusal`. Expected: the
      `--emit typescript` cases FAIL with RIDL-168.
- [ ] **Step 3: Implement** the lint change. The message says that the package
      of the nested interface gets no codec module because it has no payload
      type and no stream call.
- [ ] **Step 4: Write the Deno test** `foreign_test.ts`, in the style of
      `codec-nested/nested_test.ts`, with `slots : [demo.parts.Widget; 2]`:
  - a command on `slots(1)` reaches the port under the number of instance 1, and
    none reaches the number of instance 0;
  - an event raised under the number of instance 1 arrives as
    `{ event: "slots", index: 1, inner }`;
  - `signalChecks` has one entry per instance for the signal of `Widget`, and a
    sample on instance 1 is decoded.
- [ ] **Step 5:** Add the `justfile` block. Run `just _codec-ts-check` (needs
      Deno and `flatc`), `cargo test -p ridl-cli --test nested_refusal`,
      `cargo test -p ridlc` and `just gate-parity`. Expected: pass.
- [ ] **Step 6: Docs.** Correct every place that says TypeScript refuses a
      nested interface of another package. Find them with
      `git grep -n -e 1540 -e RIDL-168 -- docs crates AGENTS.md ':!docs/archive'`.
      In an ADR, add a dated amendment and leave dated text as it is. Then run
      `just check link-check doc-path-check story-id-check book-check`.
- [ ] **Step 7: Commit**
      `feat(ridlc): accept a nested interface of another package for TypeScript`
