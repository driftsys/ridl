# ADR-0024 — The lint registry and levels: names, the `[lints]` table, where levels apply, and SARIF

## Status

Accepted — 2026-10-04. Scope: how a warning or info diagnostic becomes a
configurable lint — which diagnostics are lints, how a project sets a level,
which commands apply the levels, how a level resolves for a file, and how
`ridl check --format sarif` projects a diagnostic. It binds every later lint
(the planned documentation lints and the planned design lints), every entry
point that reports diagnostics, and the lint names, which a `ridl.toml` refers
to.

Written from spec 0 of the devex and agent tracks brief, implemented in
driftsys/ridl#678. Sebastien agreed decisions 1 to 7 in the brainstorming
session of 2026-10-03. The maintainer's delegate took decisions 8 and 9 in the
pass-1 review of the design, PR #671. Decisions 11 and 12 and the base rule of
decision 10 come from the reviewed design (§5.3, §7.3 and §5.2/§6.1). The stage
driver added the root-scope rule for an unowned file in decision 10, the choice
in decision 12 to map the default level from the catalogue severity rather than
through `default_level`, and decisions 13 to 16 while it implemented the design,
and recorded them in the body of #678. The original design and plan are
[`docs/archive/2026-10-03-lint-foundation-design.md`](../archive/2026-10-03-lint-foundation-design.md)
and
[`docs/archive/2026-10-03-lint-foundation-plan.md`](../archive/2026-10-03-lint-foundation-plan.md);
the design's §10 holds the alternatives, restated below.

Amended by [ADR-0026](ADR-0026-doc-comments.md) (documentation in the source): a
catalogue row may declare `allow` as its default level (decisions 1, 8, 12 and
15). TYPL-410 (`doc-comment-style`) is the first row that does. ADR-0026 also
replaces decision 9: entering at a workspace member loads its workspace, and
reports on the member (issue #529).

Amended 2026-10-06 by
[ADR-0027](ADR-0027-design-lints-calibrated-on-a-corpus.md) (workspace design
lints): the catalogue severity of a design lint, and so its default level, is
derived from its precision on the evaluation corpus under `evals/`, and its
threshold is a constant beside the check, not a `[lints]` setting (decision 1).

Amended 2026-10-21 by [ADR-0030](ADR-0030-transfer-and-bound-limits.md)
(transfer and bound limits): two lints join the registry, TYPL-116
`bound-above-transfer` and RIDL-150 `payload-above-ceiling`, both at `warn`.
TYPL-116 is raised by the typl checker. RIDL-150 is raised by `ridlc` after
lowering, in `ridl check` and `ridl build`, and the language server does not run
it. Both take their level from `[lints]` like any other lint.

Amended 2026-10-24 by [ADR-0030](ADR-0030-transfer-and-bound-limits.md)
decisions 12 and 14: RIDL-151 and RIDL-152 are error codes with no lint name and
no level (decision 1), so `[lints]` cannot name them. RIDL-151 reports a payload
above a limit that a `[limits]` entry of its unit declares, and RIDL-152 reports
a `[limits.interaction]` key that names no interaction of the unit. RIDL-150
stays a lint at `warn` where no entry applies.

Amended 2026-10-30 by [ADR-0030](ADR-0030-transfer-and-bound-limits.md) decision
7 as amended: RIDL-150 `payload-above-ceiling` is retired. The number joins
`RETIRED_RIDL_CODES`, and the name is reserved in `RETIRED_LINT_NAMES` (decision
7), so a `[lints]` key that names it draws MANI-010 and is ignored (decision
11). The error RIDL-157 reports a payload above the default ceiling of its kind,
or with no finite bound, for every kind, where no `[limits]` entry gives the
interaction its limit; it has no lint name and no level (decision 1). Decision
18 names RIDL-150 as the example of a lint the language server does not run; the
text stands as written. The language server runs the size checks (RIDL-151,
RIDL-152, RIDL-157 and the MANI-022 of the `[limits]` table) through the same
`ridlc` function as `ridl check` (ADR-0030 decision 21). Because
`payload-above-ceiling` is not a lint name, a directive that names it is
TYPL-412.

Amended 2026-10-30 from the owner's decision of that day: decision 2 is changed
in place, and decisions 17 to 19 are added. A `//` line comment of the form
`// lint: allow <name> -- <reason>` allows a lint on one declaration and
everything inside it, and wins over the package's `[lints]` level, `deny`
included. Two lints join the registry, TYPL-411 `unused-lint-directive` and
TYPL-412 `malformed-lint-directive`, both at `info` (decision 18). The deferred
source attribute of the alternatives is taken in this comment form, and the
`forbid` alternative now has something to forbid and stays deferred. Decision 4
gains a sentence. Built by driftsys/ridl#1124: the checker reads directives in
`ridl_core::lint::directive`, and `apply_lint_levels` and
`report_lint_directives` apply and report them in `ridl check` (the desk check
included), `ridl build`, `ridlc check`, `ridlc build`, the language server and
the MCP tool `ridl_check`. [The lints page](../book/lints.md) and the typl
reference §13 and §16.5 describe it. The build settled these points the text
above leaves open:

- A directive that names `unused-lint-directive` or `malformed-lint-directive`
  draws TYPL-412, and the name is ignored.
- RIDL-156 `podbuf-padding-order` joins RIDL-407 as a lint that most entry
  points do not raise. A directive that names it is reported as unused only by
  the command `ridl check`. RSDL-807 `link-encoding-not-emitted` is raised only
  by a build that selects a deployment and compares a backend's `encodings`, so
  a directive that names it is reported as unused only by such a build, which
  counts a link of any declared deployment, not only the selected one, because
  the directive sits on the consumer's `requires` line, which every deployment
  shares. RSDL-808 `component-not-attachable` is raised only by a build that
  emits Rust with a `[backend.rust] encodings` list for a workspace with a
  system, so a directive that names it is reported as unused only by such a
  build.
- The language server lists no loader lint as not raised, because no directive
  can cover a loader lint.
- TYPL-411 and TYPL-412 are not reported for a file of a remote unit.
- `ridl fmt` never changes which declaration a directive names, a directive that
  names none included. When the formatter breaks a declaration, a lint directive
  at the end of its first line stays on that line, after the opening delimiter,
  also when it followed a member or an attribute on that line. A directive on a
  line where no declaration starts stays on that line: after a declaration, on
  the last line of that declaration, which keeps its source layout; after a
  block comment that leads the next member, on that comment's line. A plain `//`
  comment is placed as it was before directives existed, so the output for a
  source without a directive is unchanged.
- `ridl check` applies the report and the levels once: it starts from the
  unlevelled run (`ridlc::run_check_unlevelled`), raises RIDL-407 and RIDL-156
  when their checks run, then reports the directives and applies the levels over
  the whole run. Decisions 6 and 19 describe the two applications of the levels
  in `ridl check --baseline` as the build found them; the text stands as
  written, and the one application is the as-built behaviour.

Documents amended by the amendment of 2026-10-30: this record only.
driftsys/ridl#1124 updated the lints page, added one sentence to the typl
reference §13 (decision 17) and added the two lints to the typl reference §16.5.
It also updated the two ranges of documentation codes that name §16.5, in the
rsdl reference §16 (the codes an `.rsdl` file draws) and in the family overview
§7, to include the two new codes. The ridl reference, the general form and
ADR-0029 do not change.

It amends two records in place, in the same change:
[ADR-0002](ADR-0002-module-system.md) §4 (the `[lints]` table and its resolution
order) and [ADR-0010](ADR-0010-cli-conventions.md) decision 1 (a lint at `deny`
exits 1, and the other subcommands apply no level). Those records state the
contract their readers need; this record holds the reasoning.

The user-facing description is [the lints page of the book](../book/lints.md),
which also holds the table of lint names. The output formats are in
[the CLI reference](../book/cli-reference.md).

Amended 2026-11-25 by [ADR-0036](ADR-0036-workspace-toolchain-pins.md): the
language server reload consequence now follows the root manifest reload
contract. A member's table takes effect at the next workspace reload (a root
`ridl.toml` event) or a server restart.

## Context

The compiler already emitted warnings and infos, and none of them could be
configured. `Severity` is `Error | Warning | Info`; each emit site chose its
severity, so the catalogue's severity was a default only, and some sites
hard-coded their own. `ridl check` exited 1 only when an Error was present, with
no flag to change that. `ridl check --format` accepted `text` and `json`, so a
CI system that reads SARIF could not show findings.

The planned documentation lints (`missing-docs`, a broken `[Type]` link) and the
planned design lints need a level per lint, set per project, with the same
result in the command line, the language server and the MCP server.

The design numbers its decisions D-1 to D-9. In this record, **design D-n is
decision n** for n from 1 to 9, so a citation of "D-8" is a citation of decision
8.

## Decision

1. **Every Warning and Info catalogue code is a lint** (design D-1). Each gets a
   stable kebab-case name, carried by its row in the diagnostic catalogue, and
   its catalogue severity is its default level (Warning is `warn`, Info is
   `info`), unless the row declares `allow` as its default (`default = allow`
   after the lint name, amended by ADR-0026). Only a Warning or Info row may
   declare it, which a catalogue guard test checks. The severity of a design
   lint's row is not chosen by hand: ADR-0027 decision 4 derives it from the
   lint's precision on the evaluation corpus. A lint that is `allow` by default
   is reported only when a project sets its level. An Error code is never a lint
   and can never be configured. There is one diagnostic channel and one
   catalogue; a lint is a catalogue row that has a name. A catalogue guard test
   keeps the names well formed: every Warning or Info row has one, no Error row
   has one, every name matches `^[a-z][a-z0-9]*(-[a-z0-9]+)*$`, and no two rows
   share one.

   One consequence the maintainer accepted: RIDL-407 (`ordinal-changed`), the
   warning of the `ridl check --baseline` gate, is a lint, so a project can set
   it to `allow` and make that gate silent for ordinal changes. The book states
   this next to the lint.

2. **A level is set in the `[lints]` table of a `ridl.toml`, and a lint is
   allowed on one declaration by a `//` comment** (design D-2, changed in place
   2026-10-30; the original decision allowed no source form and kept one as a
   possible follow-up). The `[lints]` table sets a level for a whole package
   (decision 10). A **lint directive** allows one or more lints on one
   declaration:

   ```ridl,ignore
   // lint: allow missing-docs, unbounded-float -- generated from the legacy DBC
   type Raw : float
   ```

   - _Spelling._ The comment text after `//` and optional whitespace is
     `lint: allow`, one or more lint names separated by commas, then `--` and a
     reason that is not empty. Only a `//` line comment is read. A `///` doc
     comment is doc text (typl §14), and a `/* */` comment is not read, even
     when either starts with `lint:`. Comments are trivia in the CST
     (`SyntaxKind::LineComment` in `crates/ridl-syntax/src/syntax_kind.rs`), so
     the grammar does not change, and a source that compiles today compiles the
     same way.
   - _Names, not codes._ A directive names a lint by its `[lints]` name
     (decision 7), never by its code.
   - _Only `allow`._ A directive cannot set `info`, `warn` or `deny`; a
     directive with another level word is malformed (decision 18).
   - _A reason is required._ A directive with no `--` or with an empty reason is
     malformed and allows nothing.
   - _Scope._ A directive applies to a declaration, never to a line range. The
     declarations are the carriers of the typl reference §14.4: `type`, `const`,
     `struct`, `enum`, `enumset`, `union`, `interface` and `service`; a struct
     field, an enum value, an enumset bit, a union arm, an interaction
     (`signal`, `event`, `command`, `query`, `fixed`), a parameter of a
     `command` or a `query`, and a `reserved` entry; the rsdl `system`,
     `component`, `distribution`, `deployment` and `machine`, and an rsdl body
     line (`offers`, `requires`, a bare member reference). The scope is the text
     range of the declaration's syntax node and of its doc comment, so it covers
     the declaration's members and attribute blocks. A diagnostic is inside the
     scope when its primary span is.
     - A directive on its own line applies to the next declaration. Only doc
       comment lines and other directive lines may come between them, and no
       blank line may.
     - A directive at the end of a line applies to the outermost declaration
       whose first token, not counting its doc comment, is on that line. On
       `struct Pose { x: m, y: m } // lint: allow …` that is `Pose`; on the line
       of one field, it is that field.
     - A directive that applies to no declaration by these two rules, for
       example one before `package` or an `import`, one followed by a blank
       line, or one at the end of a closing `}`, is malformed.

     There is no file-level form and no disable and enable pair: the `[lints]`
     table covers a whole package. A diagnostic whose primary span is outside
     every declaration, on `package` or an `import` for example, can only be set
     by `[lints]`.
   - _Precedence._ A directive wins over the level of its lint in every
     `[lints]` table that applies to the file, `deny` included, and over the
     default level. An allowed diagnostic is removed, as `allow` in `[lints]`
     removes it, so it does not appear in the text, JSON or SARIF report.
   - _Errors stay errors._ An Error code has no lint name (decision 1), so no
     directive can name it, and an error diagnostic inside a scope is reported.
   - _Where it applies._ A directive applies where levels apply (decision 8), in
     the same step that applies them (decision 6); the commands that apply no
     level ignore directives. The language server, the command line and the MCP
     tool `ridl_check` all read the source, so they see the same directives, and
     the reason of decision 3 still holds: the editor, the command line and an
     agent agree on the levels for the same entry point.
   - _Formatter constraint._ `ridl-fmt` keeps an own-line directive directly
     above the declaration it precedes, inserts no blank line between them, and
     keeps an end-of-line directive on the line where its declaration starts.
     Otherwise formatting a file would change what the directive allows.

3. **The command line does not override levels** (design D-3). There is no
   `--deny-warnings` and no `-A`/`-W`/`-D` flag. A CI that wants stricter checks
   commits the levels to the manifest, so the editor, the command line and an
   agent agree for the same entry point.

4. **The levels are `allow`, `info`, `warn` and `deny`** (design D-4). `allow`
   removes the diagnostic. `deny` emits it with Error severity, so ADR-0010's
   rule ("a diagnostic error over the checked source" exits 1) applies with no
   new exit code. There is no `forbid`: without a source attribute there is
   nothing for it to forbid. From the amendment of 2026-10-30 a lint directive
   (decision 2) can lower any level, `deny` included. A `forbid` level that no
   directive may lower can be added if a team needs one; until then the
   directive always wins.

5. **The SARIF output carries no `helpUri` yet** (design D-5). The long-form
   error index (roadmap E4.2) is not written, and the MCP tool `ridl_explain`
   serves the catalogue offline. A `helpUri` is added when an index page exists.

6. **The registry and the step that applies levels live in `ridl-core`** (design
   D-6, approach A). The catalogue rows carry the names (`ridl_core::lint` looks
   them up), the manifest parser reads `[lints]`, and one function,
   `apply_lint_levels`, applies the levels over a diagnostic list. It is
   idempotent. The shared compile in `ridlc` does not apply levels; it carries
   the loaded `LintScopes` out on its outputs, and the entry points that report
   diagnostics apply them:
   - `ridlc::run_check` always; `ridlc::run_build_with` before its success gate
     and before it writes an artifact, when its caller passes `ApplyLints::Yes`
     (`ridl build` and `ridlc build` do; `ridl baseline` does not);
   - `ridl check --baseline`, once more over the whole run, because the CLI
     itself raises RIDL-407 after `ridlc` returns;
   - `ridlc::front_end`, with empty scopes, for `check_source` and `compile`;
   - the MCP tool `ridl_check` in path mode, with the scopes of
     `WorkspaceOutput`;
   - the language server, which applies them to the loader diagnostics in
     `load()` and to its own in `analyze`, before converting either.

   `ridlc::front_end`, which `check_source` and `compile` call, applies the
   levels with empty scopes, so only the registry defaults apply to a single
   source with no manifest.

7. **The lint names are a stable contract once released** (design D-7). A
   `ridl.toml` refers to a name, so a released name is never renamed or reused.
   A lint whose code is retired keeps its name reserved, as `RETIRED_RIDL_CODES`
   reserves codes. There is no alias mechanism. The table of names is not copied
   here: the catalogue (`diag_codes!` in `crates/ridl-core/src/diag.rs`) is its
   source, and [the lints page](../book/lints.md#the-lints) lists it, checked
   against the catalogue by `crates/ridl/tests/book_lints.rs`. A new lint adds
   its name to the catalogue row and a row to that page in the same change. It
   also updates the expected list in the `ridl-core` diagnostic test that
   compares the catalogue with the lint names.

8. **Levels apply only where diagnostics are reported to a person or an agent**
   (design D-8). These are `ridl check` (including the `--baseline` desk check),
   `ridl build`, `ridlc check`, `ridlc build`, the language server, and the MCP
   tool `ridl_check`. Every other command (`ridl diff`, `ridl test`,
   `ridl baseline`, `ridl lock`, the MCP tool `ridl_diff`, the MCP lookup tools)
   compiles with the severities the emit sites chose, so a lint at `deny` never
   makes one of them fail or exit 2. A `[lints]` table is a reporting setting;
   it does not change whether a workspace compiles. ADR-0010 decision 1 states
   the exit-code consequence. These commands still leave out a lint whose
   default is `allow` (decision 1), so that default holds on every path (amended
   by ADR-0026).

9. **Entering at a workspace member loads its workspace, and reports on the
   member** (replaced by ADR-0026; the original decision, design D-9, loaded the
   member alone). `ridl check <member>`, `ridl check` on a file inside a member,
   the MCP path mode on a member, and an editor opened on a member load the
   workspace whose `members` names the member, by the root discovery rule of
   ADR-0002 §4. The workspace root's `[lints]`, `[defaults].timing` and
   `[imports]` therefore apply to the member, and its imports of sibling members
   resolve. `ridl check`, `ridl build`, `ridl lock` and the MCP path mode report
   only the diagnostics of files under the member; the language server publishes
   the diagnostics of every loaded file.

10. **A diagnostic takes the levels of the directory that owns its primary span,
    and the root's table covers the whole root tree** (design §5.2 and §6.1; the
    root-tree rule was taken at implementation). The loader builds a map from
    directory to effective levels: one scope for the workspace root, one per
    member, one for a standalone package, none in single-file mode. The lookup
    takes the longest directory, compared component by component, that is a
    prefix of the path of the primary span's file. The map is keyed by directory
    and not by file id because a file id does not always survive: the CLI's
    RIDL-407 spans are interned after `ridlc` returns, and a file created in the
    editor after the workspace loaded has no entry. A file under the workspace
    root that no member owns, and the root `ridl.toml` itself, get the root's
    `[lints]`. A file outside the entry point's directory tree, or with no path,
    gets the registry defaults, so a dependency can never fail a project's check
    and a project's table never applies to code outside its directory.

11. **A mistake in `[lints]` never stops a check** (design §5.3). A key that is
    not a registered lint name (including a diagnostic code and the name of an
    Error code), a value that is not a string, a string that is not a level, and
    a `lints` key that is not a table each raise MANI-010 (`unknown-lint`,
    Warning) on the entry, and the entry is ignored. MANI-010 is itself a lint,
    so the table can set its level.

12. **The SARIF log is a small hand-written projection of SARIF 2.1.0** (design
    §7.3). It lives in `crates/ridl-core/src/diag/sarif.rs`, so the MCP server
    can reuse it, and uses no SARIF crate. `tool.driver.rules` lists every
    catalogue row, errors included. A rule's `defaultConfiguration.level` is
    mapped directly from the catalogue severity (Error to `error`, Warning to
    `warning`, Info to `note`), or is `none` for a row whose default is `allow`
    (amended by ADR-0026), and a result's `level` from its effective severity by
    the same mapping. `columnKind` is `unicodeCodePoints`, because RIDL columns
    count characters. The log carries no fix-its, and an `allow`ed diagnostic
    does not appear. A diagnostic with no path in the source map has no
    `locations`.

13. **SARIF artifact URIs have one base, the working directory.** A file under
    the working directory is a URI relative to it, with `/` separators and every
    segment percent-encoded, and carries `uriBaseId` `%SRCROOT%`; the run's
    `originalUriBaseIds` maps `%SRCROOT%` to the working directory as a
    `file://` URI that ends with `/`. A relative source path is joined onto the
    working directory, and `.` and `..` are resolved lexically, never through
    the filesystem. A file outside the working directory is an absolute
    `file://` URI with no `uriBaseId`; so is a file reached through a symbolic
    link that the working directory's physical path does not spell. A leading
    `..` of a relative path stays when there is no working directory to join
    onto. When the working directory cannot be read, the run has no
    `originalUriBaseIds`. A code-scanning upload run from the checkout root
    therefore resolves every URI.

14. **`ridl check --baseline` indexes declarations from the manifest root.** The
    desk check builds a declaration index so a RIDL-407 diagnostic carries a
    file. When the entry is a file or a subdirectory, the index covers the
    manifest root at or above it, the root `ridl_core::load_workspace` compiles
    from; a file with no manifest above it is indexed alone. Otherwise a change
    in a file above or beside the entry would carry a detached span, which no
    `[lints]` scope reaches, and its level would fall back to the default.

15. **`default_level` returns `Option<LintLevel>`, `None` for an Error row.** An
    Error row is not a lint and has no level; the type states that, and no
    caller can read a level off an Error code by mistake. For a row that
    declares `allow` as its default, `default_level` returns
    `Some(LintLevel::Allow)`; for any other Warning or Info row, it returns the
    level of the catalogue severity (amended by ADR-0026).

16. **ADR-0010's sentence names the two servers.** In the amended decision 1,
    "the other subcommands do not apply lint levels" excludes `ridl lsp` and
    `ridl mcp`: they apply levels to the diagnostics they report, and no exit
    code of theirs depends on a level.

17. **The directive is defined in this record, and the typl reference gained one
    sentence with the code** (2026-10-30). The typl reference §13 said a comment
    is discarded by the compiler, which stopped being true for a lint directive,
    and the reference is where an author reads the meaning of a comment. It has
    one sentence in §13: a `//` comment that starts with `lint:` is read by the
    checker as a lint directive, ADR-0024 decision 2. The reference is included
    in the book, which describes the system as built, so the sentence was added
    with the code (driftsys/ridl#1124), not before. The ridl and rsdl references
    take comments from typl and did not change.

18. **Two lints report directive mistakes, both at `info`** (2026-10-30). Both
    are TYPL-4xx, the band of the documentation rules (typl §16.5), which read
    comments and already cover ridl and rsdl sources; they are the next free
    codes after TYPL-410.
    - TYPL-411 `unused-lint-directive`: a lint that a directive names raises no
      diagnostic inside the directive's scope. Whether a diagnostic is raised is
      decided before any level is applied, so a directive that allows a lint
      which is `allow` by default, or `allow` in `[lints]`, is used when the
      emit site raises that lint. A name whose lint the entry point does not
      raise at all is never unused there: RIDL-150 in the language server, which
      does not run it, and RIDL-407 outside `ridl check --baseline`.
    - TYPL-412 `malformed-lint-directive`: a `//` comment that starts with
      `lint:` and is not a valid directive. It names a word other than `allow`;
      it names no lint; one of its names is not a lint name, which includes a
      diagnostic code and a name with no catalogue row; it has no reason; or it
      applies to no declaration (decision 2). A directive with no reason, with a
      word other than `allow`, or that applies to no declaration allows nothing.
      A name that is not a lint name is ignored, and the other names of the same
      directive still apply, as MANI-010 ignores one `[lints]` entry and keeps
      the others (decision 11).

    Two lints, not one, because the two findings call for different actions: a
    malformed directive is a mistake to fix at once, while an unused directive
    can be left on purpose, for example while a lint's precision changes, and a
    project may want to set the two levels apart. Both start at `info`, as
    ADR-0029 decision 2 requires of a new lint, and that decision is not
    amended. `info` is enough: a malformed directive allows nothing, so the
    diagnostic it was meant to allow is still reported at its own level, and an
    unused directive hides nothing.

    A directive cannot allow TYPL-411 or TYPL-412: their primary span is the
    directive itself, and a directive that could silence the report of its own
    mistake would hide that mistake. Only `[lints]` sets their levels.

19. **The unused check runs once per report** (2026-10-30). `apply_lint_levels`
    must stay idempotent (decision 6), and `ridl check --baseline` applies the
    levels twice. The step that reports TYPL-411 therefore runs over the full
    list of the diagnostics that the entry point raises, after its last
    diagnostic is raised, and a second application of the levels does not report
    a directive as unused because the first one removed what it allowed.

## Alternatives considered

From the design's §10. The numbers are the decisions that reject them.

- **Only new lints in the registry; existing warnings stay fixed.** Smaller
  today, but two kinds of warning would behave differently, and the book would
  have to explain it. Rejected for decision 1.
- **Every warning is a lint except a few hazards** (MANI-005, the lockfile write
  failure, RIDL-407). Rejected by the maintainer: one rule is easier to state.
  The uncoded lockfile write warning stays fixed anyway, because it has no code.
- **A source attribute such as `@allow(missing-docs)`.** Gives a local exception
  without turning a lint off for the whole package, but changes the language
  surface (an ADR, checked against ADR-0011, ADR-0012 and ADR-0015). Deferred
  (decision 2) until real false positives from the planned lints show the need.
  Taken on 2026-10-30 in a comment form, `// lint: allow <name> -- <reason>`,
  which gives the same local exception without changing the grammar or the
  attribute model of the general form (decision 2).
- **A line-range pair, `// lint: disable <name>` and `// lint: enable <name>`,
  or a file-level directive.** Rejected for decision 2 on 2026-10-30. A pair has
  no clear scope when one half is missing, moved or reordered by an edit, and a
  file-level form duplicates `[lints]`, which already covers a package.
- **Prior art for the directive** (2026-10-30). TypeScript has `// @ts-ignore`,
  `// @ts-expect-error`, which is itself an error when nothing on the next line
  is suppressed, and `// @ts-nocheck` for a file; none of the three selects an
  error code. ESLint has `// eslint-disable-next-line rule -- reason`, a block
  pair `/* eslint-disable rule */` and `/* eslint-enable rule */`, and an option
  that reports a directive which suppresses nothing. Deno lint has
  `// deno-lint-ignore rule`. Kotlin and detekt use the annotation
  `@Suppress("...")` on an element. ktlint 1.0 removed its `// ktlint-disable`
  and `// ktlint-enable` comment directives in favour of `@Suppress`, because
  the scope of a line-range pair was unclear. This design takes the comment and
  the required reason of ESLint, the unused report of `@ts-expect-error` and
  ESLint, and the element scope of `@Suppress`.
- **One lint for every directive mistake.** Simpler to name, but a project could
  not keep malformed directives visible while it silences unused ones. Rejected
  for decision 18.
- **Start the directive lints at `warn`.** Would need a third exception to
  ADR-0029 decision 2, and a malformed directive is already visible through the
  diagnostic it fails to allow. Rejected for decision 18.
- **A directive that names a diagnostic code.** A `[lints]` key is a name, not a
  code (decision 11); the directive follows the table so that one vocabulary
  sets levels. Rejected for decision 2.
- **`--deny-warnings`, or cargo-style `-A`/`-W`/`-D` flags.** Convenient for CI,
  but the editor and CI could then disagree. Rejected for decision 3.
- **A `helpUri` into the book, or a long-form help text per code now.** The
  first needs an anchor per code kept in sync, the second about 150 help texts.
  Deferred to the error index (decision 5).
- **Pass the levels into `ridl-sem` so each emit site checks its level (approach
  B).** Skips the work for allowed lints but changes every emit site and pass
  signature, for a saving that does not matter at current sizes. Rejected for
  decision 6.
- **Apply the levels in each front end separately (approach C).** Touches the
  fewest files, but three copies drift, and the brief asks for the same results
  everywhere. Rejected for decision 6.
- **A `forbid` level.** Has nothing to forbid without a source attribute
  (decision 4). From 2026-10-30 a directive gives it something to forbid; it
  stays deferred until a team needs a lint that no directive may lower.
- **Apply the levels inside the shared compile, for every command.** Simpler,
  with one call in `check_loaded`, but a lint at `deny` would then make
  `ridl diff` and `ridl test` exit 2, block `ridl baseline` and `ridl lock`, and
  make MCP `ridl_diff` report that the workspace does not compile. Rejected for
  decision 8: a lint level is a reporting setting.
- **Walk up from a member to its workspace root to find the root `[lints]`.**
  Would give a member entry point the same levels as a root entry point, but it
  changes the loader's root discovery, and with it how `[defaults].timing` and
  `[imports]` behave at a member, which belongs with the work on #529. Rejected
  for this record (decision 9); ADR-0026 later took this option with the work on
  #529.
- **A SARIF crate** (`serde-sarif`). The subset used is a few structs; a
  dependency is not worth it (decision 12).

The design records no alternatives for decisions 10, 11 and 13 to 16, and the
stage driver recorded none for them at implementation. The amendment of
2026-10-30 records alternatives for decisions 2 and 18, above, and none for
decisions 17 and 19.

## Consequences

- A lint added by a later spec adds a catalogue row with a name and a row on the
  lints page, and needs no change to the levels machinery. A code that an emit
  site hard-codes to a severity still follows the project's level where levels
  apply (decision 6), and keeps the hard-coded severity elsewhere (decision 8).
- `ridl build` stops on a lint at `deny` before it writes any artifact. The
  other commands of decision 8 are unaffected by a project's `[lints]`.
- Output formats: the JSON report gains an optional `lint` field (an addition,
  which the contract stability policy of ADR-0005 §7 allows), the text report
  adds a note naming the lint (it depends only on the code, so it also appears
  for commands that apply no level), and `ridl check --format sarif` is new. The
  MCP tool `ridl_explain` adds `lint` and `default_level` for a lint code.
- Amended 2026-11-25 by ADR-0036: edits to the root `[lints]` table take effect
  through the
  [root manifest reload contract](../book/release-pin.md#editors-and-agent-tools).
  A member's table takes effect at the next workspace reload (a root `ridl.toml`
  event) or a server restart. The language server does not canonicalise paths
  when it looks up a scope. The member entry point gap of the original decision
  9 was #529, which ADR-0026 closes.
- From the amendment of 2026-10-30: the directive spelling, like a lint name, is
  something a source file refers to, so once released it is stable as the lint
  names are (decision 7). Adding it and the two lints is an addition, which
  ADR-0029 decision 2 does not freeze.
- Diagnostic codes written in Markdown stay unguarded (#191) except the lint
  table of the book, which `book_lints.rs` compares with the catalogue.

## References

- [ADR-0002](ADR-0002-module-system.md) §4 — the manifest; amended with the
  `[lints]` table.
- [ADR-0010](ADR-0010-cli-conventions.md) decision 1 — exit codes; amended.
- [ADR-0005](ADR-0005-agent-enablement.md) §7 — the agent-legibility invariants,
  including the contract stability policy.
- [ADR-0026](ADR-0026-doc-comments.md) decisions 8 and 10 — the lint that is
  `allow` by default, and root discovery from a workspace member; they amend
  decisions 1, 8, 12 and 15 and replace decision 9.
- [The lints page](../book/lints.md) and
  [the CLI reference](../book/cli-reference.md).
- [The toolchain architecture technote](../technotes/walking-skeleton-architecture.md)
  — where the `lint` module, `diag::sarif` and the call sites sit.
