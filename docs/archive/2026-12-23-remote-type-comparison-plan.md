# Remote type comparison: implementation plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use
> superpowers:subagent-driven-development to implement this plan task by task.

**Goal:** `ridl diff` judges a change of a used remote declaration by the rules
it uses for a local declaration.

**Architecture:** `Pass::widths` in `crates/ridl-diff/src/remote_inline.rs`
already runs once for each remote declaration that a surviving old use reaches.
It calls the local comparison (`walk::diff_decl`,
`walk::fold_strict_enum_appends`, `classify::classify_in`) there and keeps the
breaking lines, at the consumer path.

**Tech stack:** Rust, `crates/ridl-diff`; Markdown records.

**Spec:** `docs/archive/2026-12-23-remote-type-comparison-design.md`

## Global constraints

- Only breaking changes are reported by the new comparison. `doc_only` and
  `visibility_changed` are never reported for a remote declaration.
- One line per consumer path, remote declaration, member and category.
- No new category, no change of the catalog hash, no change of a context issue.
- The lines that exist today for `kind_changed`, `enum_closed`,
  `strict_enum_append`, `width_changed`, `constraint_changed` on a scalar,
  `podbuf_remote_inline_growth`, `flatbuffers_width_change` and
  `proto3_width_change` keep their path, verdict and values. Their tests are not
  edited. A test that asserts `identical` for a change that is breaking locally
  is the one exception: name each such test in the report.
- The scalar rule (`constraint_changes`) stays the only source of
  `width_changed` and `constraint_changed` for a remote scalar type.
- The shared-context entry points report no remote line, as today.

## Review focus

- A recursive remote type: the comparison ends and gives each line once.
- One remote type reached twice from one consumer path (two fields of a remote
  struct): one line per member and category.
- A remote package that has the same declaration name as a local package: each
  reference resolves in its own package.
- A field moved and a field retyped in one change: both lines, as locally.
- A use the consumer removed or changed itself: no remote line.

Each has a test in Task 1.

## Task 1: the comparison

**Files:** modify `crates/ridl-diff/src/remote_inline.rs`,
`crates/ridl-diff/src/walk.rs` (`diff_decl` becomes `pub(crate)`),
`crates/ridl-diff/src/lib.rs` (rustdoc of `diff_refs_with_contexts_partial`);
test in `crates/ridl-diff/src/tests.rs`, `crates/ridl/tests/catalog_chain.rs`,
`crates/ridl/tests/diff_cli.rs`.

**Values.** `<id>` is the remote declaration, for example `dep.types.Reading`.

| Category                                             | before                        | after              |
| ---------------------------------------------------- | ----------------------------- | ------------------ |
| `decl_removed` of a member                           | `<id>/<member>`               | none               |
| `decl_added` of a member                             | none                          | `<id>/<member>`    |
| `member_reordered`                                   | `<id>/<member>: <local text>` | the same, new side |
| `constraint_changed` of a struct, enum, set or union | `<id>: old body`              | `<id>: new body`   |
| `init_changed` of a scalar type                      | `<id>: <local text>`          | the same, new side |
| `kind_changed`, `enum_closed`, `strict_enum_append`  | as today                      | as today           |

- [ ] **Step 1: the parity test, failing.** A table test
      `a_remote_change_is_breaking_when_the_local_change_is`. Rows are kinds of
      change:
  - struct: field removed, removed with `reserved`, renamed, reordered, inserted
    before another, retyped, made optional, appended optional, appended with a
    type whose absence is not legal, doc comment only;
  - enum and enum set: member removed, renamed, renumbered, reordered only,
    appended when strict, appended when open, closed, opened;
  - union: arm removed, renamed, retyped, reordered, appended;
  - scalar: constraint narrowed, constraint widened, backing changed, init
    changed;
  - each kind replaced by one other kind.

  Columns are the consumer positions: signal payload, event payload, fixed
  payload, command parameter, query parameter, query return, fallible return,
  stream element, array element, map key and value where the type may be one,
  tuple member, field of a local struct, arm of a local union, and one level
  deeper, inside a remote struct and a remote union. Leave a cell out only where
  the language refuses the source, and say which in a comment.

  Each cell builds two workspaces from the same sources: one where the changed
  declaration is a compared package, one where it is context only. It asserts
  that the reports agree on whether any line is breaking, and that every
  breaking remote line is at the consumer path. Known exception, asserted as
  such: a remote scalar that only a local struct reaches, which no interaction
  uses, draws no `width_changed` and no `constraint_changed`.

- [ ] **Step 2: run it.** It fails, with the unreported rows listed in one
      assertion message (collect all failing cells, then assert).
- [ ] **Step 3: implement.** In `Pass`, one method that takes the declaring
      packages, the two declarations, the path and the identity, runs the local
      comparison with each side's own packages and the new side's scope, and
      inserts each breaking change. Remove the hand-written comparisons for the
      changed kind, the closed enum and the strict append. A strict append still
      draws no width line, and a changed kind still stops the comparison of that
      declaration. The key of `width_changes` gains the member name. Keep one
      `DirectionCache` for the pass.
- [ ] **Step 4: tests of the review focus,** and tests that pin the exact path,
      before and after of one line for each row of the values table.
- [ ] **Step 5: no false line.** A pin that moves without a change of a used
      type, a changed remote type that nothing uses, and an interface renamed
      with its number kept beside an unchanged remote type each give no line.
- [ ] **Step 6: the command line.** Through a moved pin: a removed struct field,
      a renumbered enum value and a removed union arm each make `ridl diff` exit
      1, and each ends the compatible catalog history of `ridl build`.
- [ ] **Step 7: gates and commit,** `fix(ridl-diff)!:` with a `BREAKING CHANGE:`
      footer that says which comparisons exit 1 now.

## Task 2: the records

**Files:** `docs/decisions/ADR-0031-podbuf-projection-rules.md` (decision 13),
`docs/decisions/README.md`, `docs/book/stability.md`,
`docs/book/evolving-an-interface.md`, `docs/book/cli-reference.md`, and each
other record, rustdoc or `--explain` text that the change makes false.

- [ ] **Step 1:** a dated amendment (2026-12-24) in ADR-0031 decision 13 that
      states the one rule, the values table, what stays separate (encoding rules
      and the scalar rule), the scalar exception of Task 1, and which earlier
      amendments it replaces. Earlier dated text stays.
- [ ] **Step 2:** `stability.md`: one section for all stricter remote verdicts
      of this release, in place of "Closed remote enum verdicts" and "Renamed
      interfaces and remote kind changes", which are unreleased. No statement is
      lost, except that a removed struct field draws no line, which is false
      now.
- [ ] **Step 3:** `evolving-an-interface.md` and `cli-reference.md`: state the
      rule once, and remove the limits that no longer hold.
- [ ] **Step 4:** search `crates` and `docs` (not `docs/archive`) for each
      statement about what a remote change draws, and check it against the code.
- [ ] **Step 5:** gates and commit.
