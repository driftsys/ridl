# Nested instances in the deployment descriptor — implementation plan

> **For agentic workers:** REQUIRED SUB-SKILL: use
> superpowers:subagent-driven-development (recommended) or
> superpowers:executing-plans to implement this plan task by task. Steps use
> checkbox (`- [ ]`) syntax for tracking.

**Goal:** `ridl build --emit deployment` accepts a system with a nested
interface member and writes one `DeployedInterface` row per instance, with a
`nested_in` back reference, and lists each instance key in the provider's
`offers`.

**Architecture:** An additive schema change in `ridl-descriptor`
(`deployment.fbs`: a `NestedOf` table and `DeployedInterface.nested_in`), a
lowering step that reads the instance rows from each verified embedded catalog,
a verifier and JSON view that read the field, then the removal of RIDL-167 for
`Emit::Deployment` in `ridlc`. Routes and links do not change.

**Tech stack:** Rust, FlatBuffers through planus
(`cargo xtask
descriptor-codegen`), the `ridl` CLI integration tests.

**Design:** `docs/wip/2026-12-14-deployment-nested-design.md`.

## Global Constraints

- The schema change is append-only (the "Evolution" section of
  `docs/design/deployment-descriptor.md`). `SCHEMA_VERSION` stays 1. A
  descriptor of a system without nested members has the same bytes as before.
- Regenerate `crates/ridl-descriptor/src/deployment/generated.rs` with
  `cargo xtask descriptor-codegen` after the schema edit; never edit it by hand.
- Add no variant to `ridl_descriptor::deployment::VerifyError` or to
  `DeploymentLowerError`.
- Do not change `ridl_ir::codegen::lower_deployment`, the system IR, or
  `crates/ridl-sem/src/rsdl/lower.rs`.
- The `DeployedInterface` field addition breaks the `runtime-crates` surface:
  the pull request deletes the `runtime-crates` row of `freeze/surfaces.toml`
  and states the owner's approval in its description ("Approve a break" in
  `freeze/README.md`). Do not open the pull request before the owner approves.
- Plain literal English in comments and docs; no story ids in shipped docs or
  rustdoc. Commits use Conventional Commits with a scope from `.git-std.toml`.
- Implementers run the focused crate tests named in each task; CI runs the full
  gate.

## Review Focus

- `nested_in` in `deployment.fbs` has the field names, order and types of the
  catalog's `NestedOf`, and is the last field of `DeployedInterface`.
- The order of `interfaces` and of `offers` within one catalog is (number, name)
  and (number), and an instance of an outer interface outside the region is not
  written.
- A descriptor written by the old schema (a fixture of today's bytes) still
  verifies and converts.
- The doc changes do not claim routes or links per instance, and the sentence of
  ADR-0038 decision 10 that does is amended.

---

### Task 1: The schema field, the accessors, the verifier walk and the JSON view

**Files:**

- Modify: `crates/ridl-descriptor/schema/deployment.fbs`
- Regenerate: `crates/ridl-descriptor/src/deployment/generated.rs`
- Modify: `crates/ridl-descriptor/src/deployment.rs` (`walk_fields`, the
  `pub use` of `NestedOf`)
- Modify: `crates/ridl-descriptor/src/deployment/describe.rs`
- Modify: every test that builds a `DeployedInterface` field by field
  (`crates/ridl-descriptor/tests/deployment_common.rs`,
  `deployment_lower_content.rs`, `crates/ridl-loopback`,
  `crates/ridl-transport-ws` tests): add `nested_in: None`
- Test: `crates/ridl-descriptor/tests/deployment_round_trip.rs`,
  `crates/ridl-descriptor/tests/deployment_verify.rs`,
  `crates/ridl-descriptor/tests/deployment_lower.rs` (JSON view)

**Interfaces:**

```text
// deployment.fbs, namespace ridl.deployment
table NestedOf { outer: uint32; member: string (required); index: uint32 = null; }
table DeployedInterface { ...existing fields...; nested_in: NestedOf; }
// Rust: ridl_descriptor::deployment::{NestedOf, NestedOfRef}
```

- [ ] **Step 1: Write the failing tests.**
  - `a_nested_instance_row_round_trips`: a `Deployment` whose `interfaces` hold
    an outer row (number 1) and an instance row (number 7,
    `nested_in = Some(NestedOf { outer: 1, member: "slots", index: Some(0) })`)
    and a named-form row (`index: None`); `finish`, `verify`, convert back;
    assert the owned value equals the input, and the named row's `index` is
    `None`.
  - `a_descriptor_without_nested_in_verifies`: a buffer of today's schema,
    written before the field existed, kept as a byte fixture in
    `crates/ridl-descriptor/tests/fixtures/deployment-v1-no-nested.binfb`
    (written from the current `main` by a test helper, committed in Step 1);
    assert `verify` is `Ok` and every row's `nested_in()` is `Ok(None)`.
  - `a_nested_in_with_no_member_is_refused`: a buffer whose `nested_in` table
    lacks the required `member`; assert `verify` returns
    `VerifyError::Invalid(_)`.
  - `to_json_prints_nested_in_only_on_an_instance_row`: the JSON view of the
    round-trip value; assert the outer row has no `nested_in` key, the indexed
    row has `{"index":0,"member":"slots","outer":1}` and the named row has no
    `index` key.
- [ ] **Step 2: Run them and see them fail** with
      `cargo test -p ridl-descriptor --test deployment_round_trip --test deployment_verify --test deployment_lower`
      (compile failure on `nested_in` is expected for the first run; the
      assertion failures follow after the schema exists and before the walk and
      the view read it).
- [ ] **Step 3: Implement.** Append the table and the field, run
      `cargo xtask descriptor-codegen`, export `NestedOf`, read `nested_in` and
      its fields in `walk_fields`, print it in `describe.rs` as
      `crates/ridl-descriptor/src/describe.rs` prints the catalog's.
- [ ] **Step 4: Run** the command of Step 2, then
      `cargo test -p xtask descriptor` (the staleness test) and
      `cargo test -p ridl-loopback -p ridl-transport-ws`. Expected: pass.
- [ ] **Step 5: Commit**
      `feat(ridl-descriptor)!: carry nested_in on a deployed interface row`.

### Task 2: The lowering writes instance rows and instance offers

**Files:**

- Modify: `crates/ridl-descriptor/src/deployment/lower.rs` (`lower`)
- Test: `crates/ridl-descriptor/tests/deployment_lower_content.rs` (a nested
  system and catalog builder beside `system()` and `catalogs()`)

**Interfaces:** no public signature change. A private helper:

```rust
/// The instance rows of one verified catalog whose outer number is in
/// `outer`: (name, number, provisional, NestedOf), in (number, name) order.
fn instance_rows(view: CatalogRef<'_>, outer: &BTreeSet<u32>) -> Result<Vec<InstanceRow>, DeploymentLowerError>;
```

- [ ] **Step 1: Write the failing tests.** The fixture: catalog `app` with
      `Screen` (number 1, service `app.Display`), its instances `Screen.slots.0`
      (number 3) and `Screen.slots.1` (number 2), a named instance
      `Screen.slot0` (number 4), an unlisted outer `Other` (number 5) with
      instance `Other.slots.0` (number 6); component `Panel` offers
      `app.Display`; component `Reader` requires `Screen`.
  - `an_instance_row_follows_the_catalog_row`: assert `interfaces` is, in order,
    numbers `[1, 2, 3, 4]`, with names
    `["Screen", "Screen.slots.1", "Screen.slots.0", "Screen.slot0"]`, each
    instance row with `service == "app.Display"`, `inline == false`, the catalog
    row's `provisional`, and `nested_in` equal to the catalog row's.
  - `an_instance_of_an_unlisted_outer_interface_is_not_written`: no row of
    number 5 or 6.
  - `the_provider_offers_each_instance_key`: `Panel`'s `offers` is
    `[(app, 1), (app, 2), (app, 3), (app, 4)]`; `Reader`'s `offers` is empty and
    its `maps` is `["app"]`.
  - `routes_and_links_stay_at_the_outer_interface`: every `Route.number` and
    `Link.number` is 1.
  - Update `offers_and_maps_equal_the_codegen_section_for_every_placement` to
    compare the section's offers with the descriptor's offers whose key is not
    an instance row; the existing fixture has no instance, so its assertion is
    unchanged in effect.
- [ ] **Step 2: Run them and see them fail** with
      `cargo test -p ridl-descriptor --test deployment_lower_content`. Expected:
      the instance rows and offers are missing.
- [ ] **Step 3: Implement.** In the region loop, after the hash check, read the
      instance rows from `view` whose `nested_in.outer` is the number of a
      region interface; merge them with the region interfaces in (number, name)
      order; keep a map from (catalog, outer number) to instance numbers; after
      the section's offers are copied, add each instance number of an offered
      outer key and sort each catalog's keys by number.
- [ ] **Step 4: Run** `cargo test -p ridl-descriptor`. Expected: pass, and
      `two_lowerings_write_the_same_bytes` still passes.
- [ ] **Step 5: Commit**
      `feat(ridl-descriptor): list nested instances in the deployment lowering`.

### Task 3: Remove the RIDL-167 refusal for `--emit deployment`

**Files:**

- Modify: `crates/ridlc/src/lib.rs` (`Emit::accepts_nested_members`, its
  rustdoc)
- Modify: `crates/ridl/tests/nested_refusal.rs`
  (`a_deployment_follows_the_ir_rule`,
  `build_writes_a_system_whose_service_nests`)
- Test: `crates/ridlc/tests/deployment_descriptor.rs`

- [ ] **Step 1: Write the failing tests.**
  - `a_system_whose_service_nests_writes_a_deployment_descriptor` in
    `deployment_descriptor.rs`, over
    `crates/ridl/tests/fixtures/nested-members/system`: assert exit 0, one file
    `app.bench.deployment.binfb`, `verify` is `Ok`, `interfaces` holds the two
    instance rows of `Screen.slots` with `nested_in.outer` equal to the outer
    row's number, and `Panel`'s `offers` holds the outer number and both
    instance numbers.
  - Change `build_writes_a_system_whose_service_nests` to assert exit 0 for
    `--emit deployment`, and rename the doc sentence that says it is refused.
  - Change `a_deployment_follows_the_ir_rule` to assert exit 0 and a written
    file.
  - Add `a_codegen_request_beside_a_deployment_is_still_refused`:
    `--emit
    deployment,codegen-request` exits 1 with RIDL-167 naming
    `codegen-request` and writes nothing.
- [ ] **Step 2: Run them and see them fail** with
      `cargo test -p ridlc --test deployment_descriptor` and
      `cargo test -p ridl-cli --test nested_refusal`. Expected: RIDL-167 for
      `deployment`.
- [ ] **Step 3: Implement.** Move `Emit::Deployment` to the `true` arm.
- [ ] **Step 4: Run** the commands of Step 2, then
      `cargo test -p ridlc-gen-rust -p ridlc-gen-model --test parity`. Expected:
      pass.
- [ ] **Step 5: Commit**
      `feat(ridlc): accept a nested member for --emit deployment`.

### Task 4: The records and the freeze row

**Files:**

- Modify: `docs/decisions/ADR-0038-nested-members-rust-face.md` (Status; a dated
  amendment to decisions 1, 9 and 10; the Documents amended table)
- Modify: `docs/decisions/ADR-0037-nested-interface-members.md` (the 2026-12-10
  amendment paragraph of decision 7: a dated note)
- Modify: `docs/design/deployment-descriptor.md` (the contents table,
  `nested_in`, `offers`, the JSON view, the verifier, a decision with its
  alternatives, the tests table)
- Modify: `docs/specification/ridl-language-reference.md` (§14.1 and the
  RIDL-167 row of §16.4)
- Modify: `docs/specification/ridl-family-overview.md` (decision ledger rows 46
  and 47)
- Modify: `docs/book/nested-members.md` ("What is generated")
- Modify: `freeze/surfaces.toml` (delete the `runtime-crates` row; keep the name
  in `required`)

- [ ] **Step 1: Edit** each record to state decisions 1 to 8 of the design as
      built, and remove `deployment` from every list of refused emits:
      `grep -rn "deployment" docs | grep -n "RIDL-167"` must print no line that
      lists it as refused, outside `docs/archive/` and `docs/wip/`.
- [ ] **Step 2: Run** `prim fmt` on the changed Markdown, then `just check`,
      `just link-check`, `just doc-path-check`, `just story-id-check` and
      `just book-check`. Expected: pass.
- [ ] **Step 3: Run** `just freeze-check`. Expected: a notice that
      `runtime-crates` has no row, and no failure.
- [ ] **Step 4: Commit**
      `docs(ridl-descriptor): record nested instances in the deployment descriptor`.
- [ ] **Step 5: After merge**, a follow-up pull request restores the
      `runtime-crates` row with the merge commit as `baseline`.
