# Nested Interface Members (Language Surface) Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use
> superpowers:subagent-driven-development (recommended) or
> superpowers:executing-plans to implement this plan task-by-task. Steps use
> checkbox (`- [ ]`) syntax for tracking.

**Goal:** An interface or inline service body can declare a named nested member
(`slot0 : Widget`) or an indexed one (`slots : [Widget; 5]`); such a contract is
parsed, formatted, checked, locked, lowered to the IR, baselined and diffed, and
every generator refuses it with one diagnostic.

**Architecture:** A new syntax node `NestedMemberDef` joins the
`InterfaceMember` alternation. The checker resolves it, applies the rules in a
new module, and lowers it to a new `Decl.kind` arm `NestedMember` that carries
one `NestedInstance` (number, provisional) per instance. Each instance is an
interface number in the unit's `interfaces.lock` under a textual key
`<outer key>.<member>[.<index>]`; a helper in `ridl-ir` enumerates instances so
the numbering, `ridl lock`, `ridl baseline` and `ridl diff` read one walk. The
build stops at its entry point when a unit holds a nested member.

**Tech Stack:** Rust workspace (rowan parser, salsa checker, prost/protox IR,
insta snapshots), mdBook.

**Spec:** `docs/archive/2026-11-26-nested-interface-members-design.md`
(authoritative, owner-approved 2026-11-28), which narrows
`docs/wip/2026-09-21-nested-interface-design.md` (motivation, note §4 rules,
note §6 codes). Where the two differ, the 2026-11-26 design wins. Executors read
both before Task 1.

## Global Constraints

- Language surface only: no Rust face, no bounded form `[Widget; 0..5]`, no
  instance listing in the catalog, the deployment descriptor or the codegen
  `Model`, nesting depth 1.
- No change to a port trait, to `ridl-rt`, to `ridl-loopback`, or to the
  deployment descriptor format. The port key stays (interface number, ordinal).
- A contract with no nested member: IR, `interfaces.lock`, catalog and diff
  output unchanged in every byte. Every existing snapshot stays as it is.
- Count `N`: an integer literal from 1 to 255.
- Lock key: `<outer key>.<member>` (named) or `<outer key>.<member>.<index>`
  (indexed, decimal from 0); inline shape `service:<service name>.<member>…`.
- Provisional numbers: instance keys of one member in numeric index order, then
  byte order of the key over the whole unit, as today.
- IR change additive (ADR-0014): new oneof arm and new messages only.
- Shared refusal message:
  `nested interface members are not generated yet
  (driftsys/ridl#1084)`,
  naming the member.
- ADR number: ADR-0037.
- Prose is plain literal English. No story id (`E2.14`) in `crates/`,
  `docs/book/`, `docs/design/`, `docs/technotes/`, or the ridl reference (the
  book includes it); `just story-id-check` enforces this. ADRs, ROADMAP and
  `docs/wip/` may hold ids.
- Implementers run the focused crate tests named in each task; CI runs the full
  gate (`just build`).
- Conventional Commits with scopes from `.git-std.toml`; every commit ends with
  `Co-Authored-By: Claude Opus 5.5 <noreply@anthropic.com>`.
- Run `cargo xtask freeze update` when a task changes a dump under `freeze/`;
  the commit body names the changed surface.

### Diagnostic codes

Allocated from the catalogue in `crates/ridl-core/src/diag.rs`. In the
`RIDL-1xx` band the highest minted code is RIDL-157 (`diag.rs:925`); RIDL-158 is
retired (`RETIRED_RIDL_CODES`, `diag.rs:201`), and RIDL-111 is reserved by
ADR-0008 decision 21 (`diag.rs:657`), so the next free numbers are 159 upward.
In the `RIDL-4xx` band the highest is RIDL-417 (`diag.rs:1182`), so the next
free is 418.

| Code     | Severity | Meaning                                                                   | Minted in |
| -------- | -------- | ------------------------------------------------------------------------- | --------- |
| RIDL-159 | error    | nested member names an interface that has a nested member (depth)         | Task 2    |
| RIDL-160 | error    | nested interface reaches itself through nested members (cycle)            | Task 2    |
| RIDL-161 | error    | nested member carries `@` timing, a contract clause or an attribute block | Task 2    |
| RIDL-162 | error    | a public interface or a service nests an `internal` interface             | Task 2    |
| RIDL-163 | error    | nested member name does not start with an ASCII lowercase letter          | Task 2    |
| RIDL-164 | error    | nested member type is not an interface name or `[Interface; N]`           | Task 2    |
| RIDL-165 | error    | nested member count is not an integer literal from 1 to 255               | Task 2    |
| RIDL-418 | error    | an instance lock key equals another lock key of the unit                  | Task 3    |
| RIDL-166 | error    | nested member names an interface of another unit                          | Task 5    |
| RIDL-167 | error    | nested interface members are not generated yet (build, catalog, rsdl)     | Task 5    |

RIDL-164 and RIDL-165 are two codes the design does not list: the parser now
accepts any field type after `name :` (Task 2), so a struct name, a primitive,
or a range bound (`[Widget; 0..5]`, the later bounded form) needs a refusal of
its own. A code is minted in the task whose code first emits it, because
`ridl_profile_codes_match_the_catalogue` in `crates/ridlc/tests/corpus.rs`
requires every catalogued code in `RIDL_PROFILE_CODES` with a living example.

## Review Focus

- A workspace with no nested member: every existing insta snapshot, lock file
  and catalog output is unchanged. Pinned by Task 3 step "no-nesting identity".
- Provisional order of `slots.2` and `slots.10`: numeric index order, while the
  segment-wise comparison keeps the byte order of every key without a digit
  segment. Pinned in Task 3 by
  `provisional_order_is_numeric_on_an_index_segment` and
  `provisional_order_matches_byte_order_without_a_digit_segment`.
- Count lowered from 5 to 3 with no `--retire`: RIDL-409 on `slots.3` and
  `slots.4`, and the prefix `--retire Screen.slots` clears both. Pinned in Task
  3 by `lowering_a_count_orphans_the_removed_indexes` and
  `prefix_retire_retires_every_index_under_it`.
- A nested member in an inline service body: the key starts `service:` and
  `LockKey::from_str` accepts the trailing index there too. Pinned in Task 3 by
  `an_inline_shape_instance_key_round_trips`.
- A half-typed member in an editor (`slots : [Widget;` with no `]`): the parser
  recovers, the members after it keep their ordinals, and `ridl-fmt` leaves the
  file unchanged. Pinned in Task 2 by
  `unterminated_indexed_member_recovers_and_keeps_later_members` and
  `fmt_leaves_a_broken_nested_member_verbatim`.

---

### Task 1: ADR-0037, ADR-0015 amendments, reference text

**Files:**

- Create: `docs/decisions/ADR-0037-nested-interface-members.md`
- Modify: `docs/decisions/ADR-0015-qos-absorption-and-rpc-bounds.md` (decision
  16 at line 468, decision 17 at line 483: dated amendment paragraphs;
  `##
  Status` line)
- Modify: `docs/decisions/README.md` (summary row for ADR-0037)
- Modify: `docs/specification/ridl-language-reference.md` — §11 (line 1173, lock
  keys and the evolution rules of the member, which is where the reference
  states `ridl diff` verdicts), §14.0/§14.1 (lines 1537, 1571: the member form
  and its rules), §14.5 (line 1588: inline shape), the "Composing interfaces"
  subsection (line 1684: addressing), §16.1 and §16.4 tables (codes of Task 2, 3
  and 5), Appendix C (line 2386: grammar production)
- Modify: `docs/specification/ridl-family-overview.md` (decision ledger row; the
  footer lists the sections to update)

**Interfaces:**

- Consumes: nothing.
- Produces: the normative text Tasks 2 to 5 implement. The codes table above,
  the key grammar, the diff verdicts of design §5.6, and the refusal message are
  written here once; later tasks link to these sections instead of restating.

- [ ] **Step 1: Write ADR-0037**

Status `Accepted (2026-11-28)`. Decisions, one per number: (1) the surface of
design §5.1; (2) the rules of design §5.2 with the codes RIDL-159 to RIDL-165;
(3) the nested member takes an ordinal in the outer interface's ordinal space,
carries no channel, and the rsdl route table skips it (the one wire choice that
cannot be undone); (4) one interface number per instance, the key grammar,
ownership of a retired instance key, provisional order, and the statement that
locked instance numbers are neither contiguous nor ordered by index; (5) the
collision rule RIDL-418 and the lowercase rule RIDL-163; (6) prefix `--rename`
and `--retire` follow from the existing flag syntax, with no new flag (design §6
left this open; the existing `OLD=NEW` form already names a prefix); (7)
generators, `--emit catalog` and the rsdl lowering refuse with RIDL-167; IR
emits are not refused; (8) cross-unit nesting refused with RIDL-166; (9) diff
verdicts of design §5.6, one row per member with the count; (10) answers to note
§8: path form, one row, both per-instance members and an index parameter legal
with no preference. A `## Consequences` paragraph states the lock-format
extension: a toolchain older than 0.24.0 reports RIDL-410 on an indexed key and
RIDL-409 on a named-form key.

- [ ] **Step 2: Amend ADR-0015 decisions 16 and 17**

Add a paragraph headed `**Amended 2026-11-28 (ADR-0037).**` under each. Decision
16: the address gains a path below the interface bounded by the nesting depth
(`ui.Screen.slots.2.data`, `ui.Screen.slot0.data`); a nested interface's members
are not in the outer scope, so the duplicate-member rule (RIDL-144) does not
reach instances. Decision 17: letter unchanged; the allocation rule gains the
instance case.

- [ ] **Step 3: Write the reference text and the grammar production**

Appendix C production, matching the ungrammar of Task 2:

```text
NestedMemberDef = Name ':' ( PathType | '[' PathType ';' Bound ']' ) InteractionAnnotations?
```

§16 tables: one row per code of the table above, with the section it cites.

- [ ] **Step 4: Run the documentation gates that apply**

Run: `just link-check && just doc-path-check && just story-id-check` Expected:
each exits 0.

- [ ] **Step 5: Commit**

```bash
git add docs/decisions docs/specification
git commit -F - <<'EOF'
docs(adr): record nested interface members as ADR-0037

Add ADR-0037 and dated amendments to ADR-0015 decisions 16 and 17,
and describe the member form, its lock keys, its addressing and its
evolution rules in the ridl reference.

Co-Authored-By: Claude Opus 5.5 <noreply@anthropic.com>
EOF
```

---

### Task 2: Syntax, formatter, checker rules and codes RIDL-159 to RIDL-165

**Files:**

- Modify: `crates/ridl-syntax/family.ungram:203-209` (add `NestedMemberDef` to
  `InterfaceMember`, and the production)
- Modify: `crates/ridl-syntax/src/syntax_kind.rs:151` (add `NestedMemberDef`
  beside `SignalDef`)
- Regenerate: `crates/ridl-syntax/src/ast/generated.rs` with
  `cargo xtask
  codegen`
- Modify: `crates/ridl-syntax/src/ast.rs:223-250` (`InterfaceMember::Nested`),
  `ast.rs:380-400` (`is_doc_carrier`), `HasName`/`HasDocComments` impls
- Modify: `crates/ridl-syntax/src/parser.rs:1156-1222` (`interface_body`),
  `parser.rs:1214-1220` (recovery set)
- Create: `crates/ridl-syntax/test_data/parser/ok/nested_members.ridl`,
  `crates/ridl-syntax/test_data/parser/err/nested_member_unterminated.ridl` (and
  their accepted snapshots)
- Modify: `crates/ridl-fmt/src/lib.rs:620-624` (dispatch) and `:946` (new
  `format_nested_member` beside `format_interaction`); test in
  `crates/ridl-fmt/tests/ridl.rs`
- Create: `crates/ridl-sem/src/check/nested.rs` (`mod nested;` in `check.rs`)
- Modify: `crates/ridl-sem/src/check.rs:4061-4195` (member loop and
  `lower_interaction`; skip nested members in the signal pre-pass, the timing
  pass and the contract environment); tests appended to `check.rs`'s
  `mod
  tests` beside `ridl_143_reports_per_shape_in_the_list` (line 16804)
- Modify: `crates/ridl-core/src/diag.rs` (RIDL-159 to RIDL-165 after RIDL_157 at
  line 925)
- Modify: `crates/ridlc/tests/corpus.rs:570` (`RIDL_PROFILE_CODES`) and
  `crates/ridlc/tests/corpus/ridl-diag-showcase/main/*.ridl` plus its `NOTES`
- Modify: `freeze/diagnostics.txt` (regenerated)

**Interfaces:**

- Consumes: Task 1 text.
- Produces:
  - `SyntaxKind::NestedMemberDef`; `ast::NestedMemberDef` with
    `name() -> Option<ast::Name>`, `target() -> Option<ast::PathType>`,
    `count() -> Option<ast::Bound>` (`None` for the named form), `timing()`,
    `attrs()` (present only so the checker can refuse them).
  - `ast::InterfaceMember::Nested(NestedMemberDef)`.
  - `DiagCode::RIDL_159` … `DiagCode::RIDL_165`.
  - In `check/nested.rs`:
    `pub(super) struct NestedTarget { pub qualified: String,
    pub count: Option<u32> }`
    and
    `pub(super) fn check_nested_member(checker:
    &mut Checker, member: &ast::NestedMemberDef, outer_public: bool) ->
    Option<NestedTarget>`;
    `pub(super) fn reaches_itself(start: &str, edges:
    &dyn Fn(&str) -> Vec<String>) -> Option<Vec<String>>`
    (the cycle walk, depth-independent).
  - Until Task 3 the lowering emits nothing for a nested member except its
    ordinal slot: `lower_interaction` is not called for it, and the ordinal
    counter still advances. Task 3 replaces this with the IR arm.

- [ ] **Step 1: Write the failing parser tests**

`nested_members.ridl` declares `interface Widget { signal data : u8 }` and
`interface Screen { slot0 : Widget, /// doc\n slots : [Widget; 5], signal
active : u8 }`,
and an inline `service Doors { left : Widget  right : Widget }`. The ok-corpus
test `ridl_ok_corpus_is_lossless_error_free_and_matches_snapshots` picks it up.
In `crates/ridl-syntax/src/ast.rs` tests:

```rust
#[test]
fn nested_member_forms_are_interface_members() {
    let file = parse_ridl("package p\ninterface S { a : W\n b : [W; 5]\n signal s : u8 }\n");
    let members: Vec<_> = first_interface(&file).members().collect();
    assert!(matches!(&members[0], InterfaceMember::Nested(m) if m.count().is_none()));
    assert!(matches!(&members[1], InterfaceMember::Nested(m) if m.count().is_some()));
    assert!(matches!(&members[2], InterfaceMember::Signal(_)));
}

#[test]
fn unterminated_indexed_member_recovers_and_keeps_later_members() {
    let parsed = parse("package p\ninterface S { b : [W;\n signal s : u8 }\n", Profile::Ridl);
    assert!(!parsed.errors().is_empty());
    let members: Vec<_> = first_interface_of(&parsed).members().collect();
    assert!(members.iter().any(|m| matches!(m, InterfaceMember::Signal(_))));
}

#[test]
fn a_doc_comment_attaches_to_a_nested_member() {
    assert_eq!(docs_of(SyntaxKind::NestedMemberDef), ["/// doc"]);
}
```

Use the helpers that already exist in that test module (`docs_of` at line 964);
add `first_interface` only if no equivalent exists.

- [ ] **Step 2: Run them to verify they fail**

Run: `cargo test -p ridl-syntax nested` Expected: FAIL — `NestedMemberDef` and
`InterfaceMember::Nested` not defined.

- [ ] **Step 3: Implement the production**

In `interface_body`, add the arm
`Some(SyntaxKind::Ident) =>
self.nested_member()`.
`fn nested_member(&mut self)`: start `NestedMemberDef`, `self.name()`,
`self.expect(SyntaxKind::Colon)`, `self.field_type()` (it already builds
`PathType` or `ArrayType` through `array_or_map`, `parser.rs:2406`),
`self.interaction_annotations()`, finish. Add `SyntaxKind::Ident` to the
recovery predicate at `parser.rs:1214-1220` so an identifier is a sync point.
Ungrammar, regenerate, `ast.rs` enum arm, `is_doc_carrier`, `HasName`,
`HasDocComments`.

- [ ] **Step 4: Run the parser tests and accept the snapshots**

Run: `cargo test -p ridl-syntax` then `cargo insta review` (accept only the two
new snapshot files). Expected: PASS; `git status` shows no modified existing
`.snap`.

- [ ] **Step 5: Write the failing formatter tests**

In `crates/ridl-fmt/tests/ridl.rs`:

```rust
#[test]
fn nested_members_format_to_the_canonical_line() {
    let input = "package p\ninterface S {\n  slot0   :Widget\n  slots:[ Widget ;5 ]\n}\n";
    let want = "package p\ninterface S {\n  slot0 : Widget\n  slots : [Widget; 5]\n}\n";
    assert_eq!(format_ridl(input), want);
    assert_eq!(format_ridl(want), want);
}

#[test]
fn fmt_leaves_a_broken_nested_member_verbatim() {
    let input = "package p\ninterface S {\n  slots : [Widget;\n}\n";
    assert_eq!(format_ridl(input), input);
}
```

Use the file's existing format helper in place of `format_ridl` if it is named
differently. The spacing `name : Type` follows the `signal name : Type` line
`format_interaction` writes; a trailing doc comment and an annotation that the
parser accepted are kept, so a RIDL-161 source formats losslessly.

- [ ] **Step 6: Run, implement
      `format_nested_member(node: &SyntaxNode) -> Layout`, run again**

Run: `cargo test -p ridl-fmt nested` — FAIL, then PASS after adding the dispatch
arm
`SyntaxKind::NestedMemberDef => render_layout(&format_nested_member(node), indent, options)`.

- [ ] **Step 7: Write the failing checker tests**

Append to `check.rs` `mod tests`, using `check_ridl` (line 12477), `codes`
(line 6828) and `PRELUDE`:

```rust
#[test]
fn nested_members_check_clean() {
    let checked = without_missing_docs(check_ridl("app", &format!(
        "{PRELUDE}interface Widget {{\n  signal data : Speed @10ms\n}}\n\
         interface Screen {{\n  slot0 : Widget\n  slots : [Widget; 5]\n  signal a : Speed @10ms\n}}\n\
         service Doors {{\n  left : Widget\n}}\n")));
    assert_eq!(codes(&checked), Vec::<&str>::new());
}

#[test] fn ridl_159_nested_interface_that_nests() { /* Inner { w : Widget }, Outer { i : Inner } */
    assert_eq!(codes(&checked), vec!["RIDL-159"]); }
#[test] fn ridl_161_timing_on_a_nested_member() { /* slot0 : Widget @10ms */
    assert_eq!(codes(&checked), vec!["RIDL-161"]); }
#[test] fn ridl_161_attribute_block_on_a_nested_member() { /* slot0 : Widget [deprecated] style block the parser accepts */
    assert_eq!(codes(&checked), vec!["RIDL-161"]); }
#[test] fn ridl_162_public_interface_nests_internal() { /* internal interface W; interface S { w : W } */
    assert_eq!(codes(&checked), vec!["RIDL-162"]); }
#[test] fn ridl_162_inline_service_nests_internal() { assert_eq!(codes(&checked), vec!["RIDL-162"]); }
#[test] fn ridl_163_uppercase_member_name() { /* Slot0 : Widget */
    assert_eq!(codes(&checked), vec!["RIDL-163"]); }
#[test] fn ridl_164_struct_target() { /* s : Speed, Speed a type */
    assert_eq!(codes(&checked), vec!["RIDL-164"]); }
#[test] fn ridl_165_count_zero_and_256_and_range() {
    for count in ["0", "256", "0..5"] { /* slots : [Widget; {count}] */
        assert_eq!(codes(&checked), vec!["RIDL-165"], "count {count}"); } }
#[test] fn nested_member_shares_the_namespace_with_interactions() { /* a : Widget, signal a : Speed */
    assert_eq!(codes(&checked), vec!["RIDL-402"]); }
#[test] fn nested_member_takes_an_ordinal() {
    /* slot0 : Widget then signal a: the signal's Decl.ordinal is 2 */ }
#[test] fn unknown_nested_target_draws_the_unknown_name_code() { /* x : Nope */
    assert_eq!(codes(&checked), vec!["TYPL-011"]); }
```

And in `check/nested.rs` `mod tests`:

```rust
#[test]
fn reaches_itself_finds_a_cycle_at_any_depth() {
    let edges = |n: &str| match n { "A" => vec!["B".into()], "B" => vec!["A".into()], _ => vec![] };
    assert_eq!(reaches_itself("A", &edges), Some(vec!["A".into(), "B".into(), "A".into()]));
    assert_eq!(reaches_itself("C", &edges), None);
}

#[test]
fn ridl_160_is_emitted_for_a_cycle_path() { /* call the emitter on the path from the test above;
    assert the diagnostic code is RIDL-160 and the message names `A -> B -> A` */ }
```

RIDL-160 is unreachable from source at depth 1 (design §5.2), so it is tested
here only.

- [ ] **Step 8: Run them to verify they fail**

Run: `cargo test -p ridl-sem nested ridl_159 ridl_16` Expected: FAIL — codes not
catalogued.

- [ ] **Step 9: Mint the codes and implement the rules**

`diag.rs`: seven rows after RIDL_157, each with a doc comment in the style of
its neighbours naming the reference section and "Emitted by the checker". In
`check/nested.rs`: resolve the target through the same symbol lookup
`interface_member_names` uses (`check.rs:4573`); depth = the target's AST has a
`InterfaceMember::Nested`; RIDL-160 runs `reaches_itself` before RIDL-159 so the
day the depth is raised the cycle check already runs; RIDL-162 mirrors the
RIDL-143 message (`check.rs:1410`). The member enters the `seen` map of the
member loop, so RIDL-402 and RIDL-149 apply unchanged.

- [ ] **Step 10: Give every new code a living example**

Add RIDL-159, RIDL-161 to RIDL-165 as `Showcase` in `RIDL_PROFILE_CODES` with
one source line each in `ridl-diag-showcase/main` and a line in its `NOTES`;
RIDL-160 as
`Elsewhere { fixture: "crates/ridl-sem/src/check/nested.rs",
reason: "unreachable at nesting depth 1; provoked by a unit test of the
checker" }`.
Run `cargo xtask freeze update`.

- [ ] **Step 11: Run the focused tests**

Run:
`cargo test -p ridl-syntax && cargo test -p ridl-fmt && cargo test -p ridl-sem && cargo test -p ridl-core diag && cargo test -p ridlc --test corpus`
Expected: PASS; `git diff --stat -- '*.snap'` lists only new snapshots and the
showcase snapshots.

- [ ] **Step 12: Commit (three commits)**

```bash
git add crates/ridl-syntax
git commit -m "feat(ridl-syntax): parse nested interface members" -m "Co-Authored-By: Claude Opus 5.5 <noreply@anthropic.com>"
git add crates/ridl-fmt
git commit -m "feat(ridl-fmt): format nested interface members" -m "Co-Authored-By: Claude Opus 5.5 <noreply@anthropic.com>"
git add crates/ridl-sem crates/ridl-core crates/ridlc/tests freeze/diagnostics.txt
git commit -m "feat(ridl-sem): check nested interface members (RIDL-159 to RIDL-165)" -m "Co-Authored-By: Claude Opus 5.5 <noreply@anthropic.com>"
```

---

### Task 3: IR member kind, lock key grammar, numbering, `ridl lock` edits, RIDL-418

**Files:**

- Modify: `crates/ridl-ir/proto/ridl/ir/v2/ir.proto:124-141` (oneof arm 22),
  `:509-511` (comment "16–21" becomes "16–22"), new messages after `Reserved`
  (line 347)
- Modify: `docs/specification/ir-specification.md` (the two messages)
- Modify: `crates/ridl-ir/src/lib.rs:850` (new `Package::instances`, beside
  `shapes`) and `catalog_hash.rs`
- Modify: every exhaustive match on `v2::decl::Kind` in production code, found
  with `grep -rln "Kind::ReservedSlot" crates --include=*.rs`:
  `ridl-backend-proto/src/lib.rs`, `ridl-backend-flatbuffers/src/lib.rs`,
  `ridl/src/main.rs`,
  `ridl-ir/src/{catalog_hash.rs,lib.rs,projection/size.rs,projection/size/proto3.rs,codegen/lower.rs,codegen/deployment.rs}`,
  `ridl-descriptor/src/lower.rs`, `ridl-sem/src/rsdl/lower.rs`,
  `ridl-diff/src/{walk.rs,classify.rs,unit_verdict.rs}`,
  `ridl-lsp/src/{hover.rs,inlay.rs}`
- Modify: `crates/ridl-core/src/interface_lock.rs:119-146` (`FromStr`)
- Modify: `crates/ridl-sem/src/check.rs:279-400` (`check_package`: number
  instances, retired-key owner at line 355), `:406-560` (`UnitNumbering`,
  `number_unit`, `provisional_order`), `check/nested.rs` (lowering)
- Modify: `crates/ridl/src/lock.rs:316-352` (`allocate`), `:482-645` (`edit`),
  `:783-799` (`is_declared`, `is_provisional`)
- Modify: `crates/ridl-core/src/diag.rs` (RIDL-418 after RIDL_417)
- Test: `crates/ridl-core/src/interface_lock.rs` tests, `check.rs` tests (with
  `check_ridl_with_lock`, line 17412), `crates/ridl/tests/lock_cli.rs`

**Interfaces:**

- Consumes: `ast::NestedMemberDef`, `check/nested.rs::NestedTarget` (Task 2).
- Produces:
  - proto: `NestedMember nested_member = 22;` in `Decl.kind`;
    `message NestedMember { string interface_ref = 1; optional uint32 count = 2;
    repeated NestedInstance instances = 3; }`
    and `message NestedInstance { uint32 number = 1; bool provisional = 2; }`.
    `Decl.name` holds the member name and `Decl.ordinal` its ordinal;
    `interface_ref` is the qualified name (`ui.Widget`); `instances` has one
    element for the named form and `count` elements in index order otherwise.
    (`InstanceNumber` already names a component instance in `system.proto:162`,
    hence `NestedInstance`.)
  - `ridl_ir::v2::InstanceSlot<'a> { pub shape: InterfaceShape<'a>, pub member:
    &'a Decl, pub index: Option<u32>, pub instance: &'a NestedInstance }`;
    `impl Package { pub fn instances(&self) -> impl Iterator<Item =
    InstanceSlot<'_>>; pub fn instance_name(&self, slot: &InstanceSlot<'_>) ->
    String }`
    — `instance_name` is `catalog_name(&slot.shape)` + `.member` + `.index` when
    indexed; the caller wraps it in `LockKey::Service` when
    `slot.shape.is_inline()`, else `LockKey::Interface`.
  - `UnitNumbering.collisions: Vec<LockKey>` (instance keys equal to another key
    of the unit).
  - `DiagCode::RIDL_418`.

- [ ] **Step 1: Write the failing lock-key tests**

In `interface_lock.rs` tests:

```rust
#[test]
fn an_index_segment_is_accepted_after_an_identifier() {
    assert_eq!(key("cluster.Screen.slots.0"), LockKey::Interface("cluster.Screen.slots.0".into()));
    assert!("cluster.0".parse::<LockKey>().is_ok());
    assert!("0".parse::<LockKey>().is_err());
    assert!("cluster.Screen.0.1".parse::<LockKey>().is_err());
    assert!("cluster.Screen.slots.01".parse::<LockKey>().is_err());
}

#[test]
fn an_inline_shape_instance_key_round_trips() {
    let k = key("service:veh.body.Doors.left");
    assert_eq!(k.to_string(), "service:veh.body.Doors.left");
    assert_eq!(key("service:veh.body.Doors.slots.4").to_string(), "service:veh.body.Doors.slots.4");
}
```

A leading zero is refused so each index has one spelling.

- [ ] **Step 2: Run, implement, run**

Run: `cargo test -p ridl-core interface_lock` — FAIL, then PASS. Rule in
`from_str`: split on `.`; every segment `is_ident`, except that the last segment
may be a decimal without a leading zero (`0` or `[1-9][0-9]*`) when there are at
least two segments and the one before it is an identifier.

- [ ] **Step 3: Write the failing IR and numbering tests**

In `check.rs` tests:

```rust
#[test]
fn instances_take_numbers_in_index_order() {
    // Screen { slots : [Widget; 11] } with no lock.
    let numbers = instance_numbers(&checked, "Screen", "slots");
    assert_eq!(numbers.len(), 11);
    assert!(numbers.windows(2).all(|w| w[0] < w[1]), "slots.2 before slots.10: {numbers:?}");
    assert!(checked_nested(&checked, "Screen", "slots").instances.iter().all(|i| i.provisional));
}

#[test]
fn locked_instance_numbers_are_read_from_the_lock() {
    // lock: next 20, Widget 3, Screen 4, Screen.slot0 9
    assert_eq!(instance_numbers(&checked, "Screen", "slot0"), vec![9]);
}

#[test]
fn provisional_order_is_numeric_on_an_index_segment() {
    let mut keys = vec![key("S.slots.10"), key("S.slots.2"), key("S.slotsX")];
    sort_provisional(&mut keys);
    assert_eq!(keys, vec![key("S.slots.2"), key("S.slots.10"), key("S.slotsX")]);
}

#[test]
fn provisional_order_matches_byte_order_without_a_digit_segment() {
    let names = ["a.c", "ab.c", "a_b", "a.b.C", "service:a", "a"];
    // sorted with the new order == sorted by (name bytes, is_service) as before
}

#[test]
fn lowering_a_count_orphans_the_removed_indexes() {
    // lock holds Screen.slots.0..4; source says [Widget; 3]
    assert_eq!(codes_all(&checked), vec!["RIDL-409", "RIDL-409"]);
}

#[test]
fn a_retired_index_key_goes_on_the_outer_interfaces_package() {
    // unit `app`, package app.cluster declares Screen; lock retires cluster.Screen.slots.4
    assert!(cluster_package.ir.retired.iter().any(|r| r.name == "cluster.Screen.slots.4"));
}

#[test]
fn ridl_418_instance_key_equals_another_key() {
    // package app.cluster.Screen declares `interface slot0`, package app.cluster
    // declares Screen { slot0 : Widget }
    assert!(codes_all(&checked).contains(&"RIDL-418"));
}

#[test]
fn a_package_without_nested_members_lowers_byte_identically() {
    // compare prost-encoded IR of PRELUDE + two interfaces + a service before
    // and after: encode, then assert no field 22 appears and the bytes equal a
    // checked-in expectation produced on main.
}
```

`instance_numbers` and `checked_nested` are small test helpers in the same
module: walk `checked.ir.interfaces`, find the member `Decl`, return its
`NestedMember`.

- [ ] **Step 4: Run them to verify they fail**

Run:
`cargo test -p ridl-sem instance provisional_order lowering_a_count ridl_418 retired_index`
Expected: FAIL to compile (`NestedMember` not defined).

- [ ] **Step 5: Implement the IR arm and make every match exhaustive**

Proto messages and arm as in Interfaces. For each match site listed in Files: a
backend, the descriptor lowering, the codegen `Model` lowering and the rsdl
route table skip the arm (the build refuses before they run, Task 5, so no
output is ever affected); the size projection skips it (no payload);
`catalog_hash.rs` hashes `name`, `ordinal`, `interface_ref`, `count`; LSP hover
and inlay show `nested Widget[5]`. In `ridl-diff/src/walk.rs`: `kind_name_opt`
returns `"nested"`, `kind_discriminant` returns 13, and in `diff_interaction` a
same-kind pair whose `interface_ref` or `count` differs emits
`Category::KindChanged` with before and after `nested Widget[5]`; the
`instances` field is not compared here (Task 4 compares numbers). This interim
verdict is breaking and Task 5 replaces it. `lower_interaction` lowers the
member with `instances` holding `count.unwrap_or(1)` zeroed `NestedInstance`s.

- [ ] **Step 6: Implement numbering**

`number_unit` (`check.rs:468`) adds one key per `Package::instances()` slot to
`keys`; `provisional_order` compares the key text segment by segment, two
all-digit segments numerically, any other pair by bytes (a `.` sorts below every
identifier byte, so this equals today's byte order on keys without a digit
segment). A key already in `numbers` when an instance key is inserted, or an
instance key that another shape later claims, goes to `collisions` instead of
the `continue` guard at line 503. `check_package`'s `number` step fills each
`NestedInstance` from `numbering.numbers`. RIDL-418 is reported by the package
that declares the instance, at the member name: `lower_package` records each
nested member's name range in `CheckedPackage` (new field
`nested_sites:
Vec<(String, TextRange)>`, keyed by the instance name prefix) for
this.

- [ ] **Step 7: Implement the retired-key owner**

Replace the owner computation at `check.rs:355` with
`fn retired_owner(unit:
&str, key: &str, lock: &InterfaceLock, unit_packages: &[String]) ->
Option<String>`:
today's `rsplit_once('.')` owner when it is a package of the unit; otherwise,
when the key is an instance key of an outer key `O` (strip a trailing decimal
segment, then one identifier segment; `O` must be a key the lock holds, live or
retired), the owner of `O`; otherwise `None` (the anchor). The test
`a_retired_index_key_goes_on_the_outer_interfaces_package` pins it, and the
existing retired-entry tests stay green, which pins that a lock without instance
keys is placed as before.

- [ ] **Step 8: Run the sem and lock-key tests**

Run:
`cargo test -p ridl-core && cargo test -p ridl-ir && cargo test -p ridl-sem`
Expected: PASS.

- [ ] **Step 9: Write the failing `ridl lock` CLI tests**

In `crates/ridl/tests/lock_cli.rs`, with a fixture written into a temp dir the
way the file's other tests do:

```rust
#[test] fn lock_allocates_instance_keys() {
    // Screen { slot0 : Widget; slots : [Widget; 2] }
    // stdout lists `allocated Screen.slot0 N`, `allocated Screen.slots.0 N+1`, `allocated Screen.slots.1 N+2`
}
#[test] fn prefix_retire_retires_every_index_under_it() {
    // lock has Screen.slots.0..4, source has [Widget; 3]: `ridl lock --retire Screen.slots`
    // retires only slots.3 and slots.4; `ridl check` then exits 0.
}
#[test] fn prefix_rename_renames_every_index() {
    // `--rename Screen.slots=Screen.panels` after the source rename keeps every number.
}
#[test] fn renaming_the_outer_interface_carries_its_instance_keys() {
    // `--rename Screen=Display`: Screen.slot0 becomes Display.slot0 with the same number.
}
#[test] fn retiring_the_outer_interface_retires_its_instance_keys() {}
#[test] fn retiring_a_declared_instance_is_refused() {
    // exit code 2, stderr says `is still declared`.
}
```

- [ ] **Step 10: Implement the `ridl lock` edits**

`allocate` also collects `package.instances()` with `instance.provisional`.
`is_declared` and `is_provisional` also read instance names. In `edit`, for
`RenameInterface(old, new)` and `RetireInterface(key)`: when `old` (or `key`)
has a live entry, apply the edit to it and then to every live key that starts
with `old.` and is not a declared shape key (an interface shape whose name
happens to start with the prefix is not carried); when it has no entry but live
keys exist under `old.`, apply the edit to each of them, each target
`new.<rest>` being provisional. No new flag (ADR-0037 decision 6).

- [ ] **Step 11: Run the CLI tests**

Run: `cargo test -p ridl-cli --test lock_cli` Expected: PASS.

- [ ] **Step 12: No-nesting identity**

Run:
`cargo test -p ridlc --test corpus && cargo test -p ridl-cli --test identity_fixture && cargo test -p ridl-diff`
Expected: PASS with no changed snapshot (`git status --porcelain -- '*.snap'` is
empty). Mint RIDL-418 with a `Showcase` example if the showcase can hold an
interface named in lowercase in a package with an uppercase segment, else
`Elsewhere` with a fixture under `crates/ridl/tests/fixtures/`; run
`cargo xtask
freeze update`.

- [ ] **Step 13: Commit**

```bash
git add crates docs/specification/ir-specification.md freeze
git commit -F - <<'EOF'
feat(ridl-sem)!: number nested interface instances in interfaces.lock

Lower a nested member to the new NestedMember IR kind, give each
instance an interface number under the key <outer>.<member>[.<index>],
carry instance keys with an outer --rename or --retire, apply a prefix
--rename or --retire to every index, and refuse an instance key that
equals another lock key (RIDL-418).

BREAKING CHANGE: interfaces.lock may hold instance keys; a toolchain
older than 0.24.0 reports RIDL-410 on an indexed key and RIDL-409 on a
named-form key.

Co-Authored-By: Claude Opus 5.5 <noreply@anthropic.com>
EOF
```

---

### Task 4: Baseline RIDL-411 and RIDL-412, and diff number matching over instances

**Files:**

- Modify: `crates/ridl/src/main.rs:1527-1660` (`interface_refusals`, new
  `instance_refusals` beside `dropped_numbers` at line 1661)
- Modify: `crates/ridl-diff/src/walk.rs:455-520` (`Matching`), `:705-731`
  (`emit_number`, `number_detail`)
- Modify: `crates/ridl-diff/src/lib.rs:457` (the `frozen` predicate reused)
- Test: `crates/ridl/tests/baseline_gate.rs`, `crates/ridl-diff/src/tests.rs`,
  `crates/ridl/tests/diff_interface_number.rs`

**Interfaces:**

- Consumes: `Package::instances`, `Package::instance_name`, `NestedInstance`
  (Task 3).
- Produces: `ridl_diff::walk::InstanceMatching<'a>` with
  `fn new(old: &[&'a
  v2::Package], new: &[&'a v2::Package]) -> Self` and
  `fn pair(&self, package:
  &str, name: &str) -> Option<(&'a v2::Package, InstanceSlot<'a>)>`
  (pairs by frozen number within the unit) and
  `fn retires(&self, unit: &str, number: u32)
  -> bool`. Task 5 reads it for
  the member rows.

- [ ] **Step 1: Write the failing baseline tests**

In `baseline_gate.rs`, following the file's fixture pattern:

```rust
#[test] fn baseline_refuses_a_provisional_instance_number() {
    // Screen { slot0 : Widget } with Widget and Screen locked, slot0 not:
    // `ridl baseline` exits 1, stderr has RIDL-411 and names `Screen.slot0`.
}
#[test] fn baseline_refuses_an_instance_number_dropped_without_retirement() {
    // published with [Widget; 3] all locked; lock line `Screen.slots.2` deleted by hand
    // and count lowered to 2: RIDL-412 names `Screen.slots.2` and its number.
}
#[test] fn baseline_accepts_a_lowered_count_with_the_index_retired() {}
```

- [ ] **Step 2: Run, implement, run**

Run: `cargo test -p ridl-cli --test baseline_gate instance` — FAIL, then PASS.
RIDL-411: `interface_refusals` also walks `package.instances()` and refuses each
`instance.provisional`, the message naming `instance_name`. RIDL-412:
`fn dropped_instance_numbers<'a>(published: &'a [v2::Package], fresh: &'a
[v2::Package]) -> Vec<(&'a v2::Package, String, u32)>`
— every published instance number that is frozen and non-zero, absent from the
fresh instances and shapes of its unit, and not among the fresh `retired`
numbers. It reads the snapshots directly rather than the diff report, so it does
not depend on a diff category.

- [ ] **Step 3: Write the failing diff matching tests**

In `crates/ridl-diff/src/tests.rs`:

```rust
#[test] fn an_instance_number_frozen_in_place_is_interface_frozen() {
    // old provisional 7, new locked 7 at `Screen.slot0`
    assert_eq!(categories(&report), vec![Category::InterfaceFrozen]);
}
#[test] fn an_instance_number_changed_at_one_path_is_breaking() {
    // `Screen.slots.1` old 8, new 12
    assert_eq!(categories(&report), vec![Category::InterfaceNumberChanged]);
    assert_eq!(report.verdict(), Verdict::Breaking);
}
#[test] fn an_instance_change_path_names_the_member_and_index() {
    assert_eq!(report.changes[0].path, "app/Screen/slots.1");
}
#[test] fn an_unchanged_nested_member_reports_nothing() {}
```

- [ ] **Step 4: Run, implement `InstanceMatching`, run**

Run: `cargo test -p ridl-diff instance` — FAIL, then PASS. Instances are paired
by path first (`instance_name`), then `emit_number` runs on the pair exactly as
it does for a shape; the pairing by frozen number is built for Task 5 (a member
renamed with `--rename` keeps its numbers). The path is
`<package>/<outer>/<member>[.<index>]`.

- [ ] **Step 5: Commit**

```bash
git add crates/ridl crates/ridl-diff
git commit -m "feat(ridl-diff): match nested instance numbers in baseline and diff" -m "Co-Authored-By: Claude Opus 5.5 <noreply@anthropic.com>"
```

---

### Task 5: Diff categories, refusals, LSP and MCP, book chapter, ROADMAP

**Files:**

- Modify: `crates/ridl-diff/src/lib.rs:131-334` (new categories), `:948`
  (`category_word`), `:1017` (`heading`); `classify.rs:95-160` (verdicts),
  `:1248` (`explain`); `walk.rs:958` (replace the Task 3 interim arm)
- Modify: `crates/ridl/src/main.rs:931-960` (`MEMBER_CATEGORIES` /
  `ORDINAL_CATEGORIES` when a new category is a member change)
- Modify: `crates/ridl-core/src/diag.rs` (RIDL-166, RIDL-167)
- Modify: `crates/ridl-sem/src/check/nested.rs` (RIDL-166)
- Modify: `crates/ridlc/src/lib.rs:1436-1452` (refusal beside the plugin
  resolution error in `run_build_inner`), using
  `crates/ridlc/src/design_lints/sites.rs` (`sites.member`) for the span
- Modify: `crates/ridl-sem/src/rsdl/resolve.rs:66-108` (refusal per closure
  service, before RSDL-408)
- Modify: `crates/ridlc/src/deps.rs:84` (`references_of`: follow
  `nestedMember.interfaceRef`); `crates/ridl-lsp/src/{hover.rs,nav.rs}`
- Create: `docs/book/nested-members.md`; Modify: `docs/book/SUMMARY.md:15`
  (after "Evolving an interface")
- Modify: `docs/ROADMAP.md:1178` (E2.14 row: language surface landed; Rust face
  and bounded form named as follow-ups with their issues)
- Test: `crates/ridl-diff/src/classify/classify_tests.rs`,
  `crates/ridl/tests/diff_cli.rs`, a new `crates/ridl/tests/nested_refusal.rs`
  with fixtures under `crates/ridl/tests/fixtures/nested-members/`,
  `crates/ridl-sem/src/rsdl/` tests, `crates/ridl-mcp/src/{query.rs,refs.rs}`
  tests, `crates/ridl-lsp` tests, `crates/ridl/tests/book_examples.rs` (runs the
  new fence)

**Interfaces:**

- Consumes: `InstanceMatching` (Task 4), `NestedMember` (Task 3).
- Produces:
  `Category::{NestedCountRaised, NestedCountLowered,
  NestedMemberRenamed, NestedTargetChanged, NestedDepthIntroduced}`,
  words `nested_count_raised`, `nested_count_lowered`, `nested_member_renamed`,
  `nested_target_changed`, `nested_depth_introduced`; `DiagCode::RIDL_166`,
  `DiagCode::RIDL_167`;
  `ridlc::nested_refusals(packages: &[&v2::Package],
  sites: &Sites) -> Vec<Diagnostic>`.

- [ ] **Step 1: Write the failing classify tests**

One per row of design §5.6, in `classify_tests.rs`:

```rust
#[test] fn count_raised_is_compatible() { /* [W;5] -> [W;6] */
    assert_eq!(rows(&r), vec![(Category::NestedCountRaised, Verdict::Compatible)]);
    assert_eq!(r.changes[0].before.as_deref(), Some("5"));
    assert_eq!(r.changes[0].after.as_deref(), Some("6")); }
#[test] fn count_lowered_with_indexes_retired_is_compatible() {}
#[test] fn count_lowered_without_retirement_is_breaking() {}
#[test] fn named_member_removed_with_tombstone_and_retired_keys_is_compatible() {}
#[test] fn named_member_removed_without_tombstone_is_breaking() {}
#[test] fn member_renamed_with_lock_rename_is_compatible() {
    assert_eq!(heading(Category::NestedMemberRenamed), Some("compatible on the wire, visible in source")); }
#[test] fn named_to_indexed_switch_is_a_removal_and_an_addition() {}
#[test] fn target_changed_is_breaking() {}
#[test] fn a_change_inside_the_nested_interface_is_reported_once() {
    // Widget gains a signal in place (insert); Screen nests [Widget; 5]:
    assert_eq!(r.changes.iter().filter(|c| c.path.starts_with("app/Widget")).count(), 1);
    assert!(r.changes.iter().all(|c| !c.path.contains("slots."))); }
#[test] fn first_nested_member_in_a_nested_interface_is_visible_in_source() {
    assert_eq!(rows(&r), vec![(Category::NestedDepthIntroduced, Verdict::Compatible)]);
    assert_eq!(heading(Category::NestedDepthIntroduced), Some("compatible on the wire, visible in source")); }
#[test] fn every_new_category_has_an_explain_entry() {
    for c in [/* the five */] { assert!(explain(c).contains(category_word(c))); } }
```

- [ ] **Step 2: Run, implement, run**

Run: `cargo test -p ridl-diff nested count_ target_changed first_nested` — FAIL,
then PASS. The member row reads `InstanceMatching`: a lowered count is
compatible when every removed index's number is retired on the new side. The
`explain` text of `nested_depth_introduced` says the change is compatible on the
wire and makes the nesting interface fail RIDL-159.

- [ ] **Step 3: Write the failing refusal tests**

`crates/ridl/tests/nested_refusal.rs`, fixture `nested-members/` (one unit,
`Screen { slots : [Widget; 2] }`, and a `system` with a component offering a
service that lists `Screen`):

```rust
#[test] fn build_refuses_every_code_emit() {
    for emit in ["rust", "ts", "proto", "flatbuffers", "podbuf", "catalog"] {
        // `ridl build --emit {emit}` (or the ridlc equivalent): exit 1, stderr has
        // RIDL-167, names `slots`, and the out dir is empty.
    } }
#[test] fn build_writes_ir_emits() { /* --emit ir-json succeeds and the file holds nestedMember */ }
#[test] fn a_unit_without_nested_members_still_builds() { /* sibling fixture */ }
#[test] fn check_refuses_a_system_whose_service_nests() { /* `ridl check`: RIDL-167 at the offers line */ }
#[test] fn diff_refuses_a_system_whose_service_nests() {}
#[test] fn ridl_166_cross_unit_nested_member() { /* two-member workspace fixture */ }
```

And in the rsdl tests: `a_nested_instance_does_not_satisfy_requires` (a
component `requires Widget`, Widget only nested: RSDL-403) and
`a_nested_instance_does_not_count_for_rsdl_408` (Widget listed by one service
and nested in another's interface: no RSDL-408).

- [ ] **Step 4: Run, implement, run**

Run:
`cargo test -p ridl-cli --test nested_refusal && cargo test -p ridl-sem rsdl` —
FAIL, then PASS. Mint RIDL-166 and RIDL-167 (`Elsewhere`, fixtures under
`crates/ridl/tests/fixtures/nested-members/`). `nested_refusals` runs in
`run_build_inner` when `generates_code` or a deployment is written, before any
backend, so nothing is partly built; IR dump emits skip it (`Emit::is_ir_dump`).
`resolve` emits RIDL-167 at `offers_site` for each closure service with an
inline or listed interface that has a nested member. Run
`cargo xtask freeze
update`.

- [ ] **Step 5: Write the failing tooling tests, implement, run**

```rust
// ridl-mcp query.rs
#[test] fn list_interactions_lists_a_nested_member() {
    assert_eq!(out.interactions[0]["nestedMember"]["interfaceRef"], "app.Widget");
    assert_eq!(out.interactions[0]["nestedMember"]["count"], 5); }
// ridl-mcp refs.rs
#[test] fn references_to_a_nested_interface() { /* references of app.Widget include Screen with interaction `slots` */ }
// ridl-lsp
#[test] fn hover_on_a_nested_member_target_shows_the_interface() {}
#[test] fn goto_definition_on_a_nested_member_target() {}
```

Run: `cargo test -p ridl-mcp nested && cargo test -p ridl-lsp nested` — FAIL,
then PASS. `freeze/mcp.txt` should not change (`interactions/items` is `any`);
if `cargo xtask freeze update` changes it, the commit body flags the `mcp`
surface.

- [ ] **Step 6: Write the book chapter**

`docs/book/nested-members.md`: one verified fence `` ```ridl `` declaring its
own package (unique book-wide, for example `book.nested`) with `Widget`, a
`Screen` holding `slot0 : Widget` and `slots : [Widget; 3]`, and doc comments;
the lock keys it gets; the addressing; evolution (raise, lower with
`--retire
Screen.slots`, rename); the statement that nested members are not
generated yet (driftsys/ridl#1084) and that both per-instance members and an
index parameter are legal. No `system` fence (the book holds exactly one,
RSDL-601). Link to ADR-0037 and the reference sections instead of restating
them.

- [ ] **Step 7: Run the doc and book checks**

Run:
`cargo test -p ridl-cli --test book_examples && just book-check && just link-check && just doc-path-check && just story-id-check`
Expected: each passes.

- [ ] **Step 8: Update the ROADMAP row and commit**

```bash
git add crates/ridl-diff crates/ridl/src/main.rs
git commit -m "feat(ridl-diff): classify nested member changes" -m "Co-Authored-By: Claude Opus 5.5 <noreply@anthropic.com>"
git add crates/ridlc crates/ridl-sem crates/ridl-core crates/ridl/tests freeze
git commit -m "feat(ridlc): refuse to generate nested interface members (RIDL-166, RIDL-167)" -m "Co-Authored-By: Claude Opus 5.5 <noreply@anthropic.com>"
git add crates/ridl-lsp crates/ridl-mcp
git commit -m "feat(ridl-lsp): hover and navigate nested member targets" -m "Co-Authored-By: Claude Opus 5.5 <noreply@anthropic.com>"
git add docs/book docs/ROADMAP.md
git commit -m "docs(ridl): document nested interface members in the book" -m "Co-Authored-By: Claude Opus 5.5 <noreply@anthropic.com>"
```

---

## Where the code differs from the design

- Design §5.9 and the task brief name "ridl reference §15 (diff)". §15 of
  `docs/specification/ridl-language-reference.md:1855` is "Conventions"; the
  reference states `ridl diff` verdicts in §11 (lines 1173-1318). Task 1 writes
  the diff rules in §11.
- Design §5.7 cites `system.proto:253-276, 438-444` for the `Route` and
  `RegionInterface` tables. Lines 250-276 hold `Region` and `RegionInterface`;
  lines 436-446 hold `Distribution` (interface number and member ordinal). The
  argument holds (no place for instance numbers); Task 5 refuses as designed.
- `InstanceNumber` is already a message of `system.proto:162`, so the IR's
  per-instance message is `NestedInstance`.
- Design §5.8 expects `ridl_list_interactions` may need a flagged `mcp` freeze
  change. `list_interactions` (`crates/ridl-mcp/src/query.rs:315`) serializes
  each IR `Decl` as JSON and the frozen schema types the items as `any`
  (`freeze/mcp.txt:213`), so the new kind appears with no schema change.
- The book has no interface chapter; Task 5 adds `nested-members.md` after
  "Evolving an interface".
