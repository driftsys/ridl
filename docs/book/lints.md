# Lints

A lint is a diagnostic that a project can turn off, report at a different
severity, or turn into an error. Every warning and every info diagnostic in the
catalogue is a lint: each has a stable kebab-case name, and its catalogue
severity is its default level, unless the table at the end of this page gives
its default as `allow`. A lint that is `allow` by default is reported only when
a project sets its level. An error diagnostic is never a lint, and its severity
cannot be changed.

The lint name appears in every report of a lint diagnostic. The JSON report of
[`ridl check --format json`](cli-reference.md#ridl-check) carries it in the
`lint` field, and the text report adds a note after the snippet:

```text
warning[TYPL-102]: `float` without both a range and a `step`
  ┌─ ./demo.ridl:3:15
  │
3 │ type Broken : km/h [250.0..0.0]
  │               ^^^^
  │
  = lint: `unbounded-float` (set its level in `[lints]` in ridl.toml)
```

## Levels

A lint has one of four levels:

- `allow` removes the diagnostic from the report.
- `info` reports the diagnostic as an info.
- `warn` reports the diagnostic as a warning.
- `deny` reports the diagnostic as an error. In `ridl check`, `ridl build`,
  `ridlc check` and `ridlc build`, an error makes the command exit 1, so a lint
  at `deny` fails the run the same way any other error does.

No lint defaults to `deny`.

## The `[lints]` table

A level is set in the `[lints]` table of a `ridl.toml`. Each key is a lint name
and each value is one of the strings `allow`, `info`, `warn` or `deny`:

```toml
[lints]
missing-timing = "deny"
shared-error-type = "allow"
```

A package manifest and a workspace manifest both accept the table. There is no
command-line flag that changes a level. A source comment can allow a lint on one
declaration (see
[Allowing a lint on one declaration](#allowing-a-lint-on-one-declaration)), but
nothing in the source raises a level: a CI that wants stricter checks commits
the levels to the manifest, so the editor, the command line and an agent see the
same levels for the same entry point.

The level of a lint for a package is resolved key by key, and a later source
replaces an earlier one:

1. the default level from the table below;
2. the `[lints]` table of the workspace root manifest, when the package is a
   workspace member;
3. the package's own `[lints]` table.

A diagnostic takes the levels of the package whose directory contains the file
of its primary span. In a workspace, the root's `[lints]` table covers the whole
directory tree of the root: a file under the workspace root that no member
contains, and the root `ridl.toml` itself, take the root's levels. A file
outside the directory tree of the entry point (the standard library, a fetched
import, an editor buffer outside the project) uses the default levels, so a
project's `[lints]` never applies to code outside its directory. When there is
no manifest at all, for example `ridl check` on a single file outside any
package, the default levels apply.

**A member loads its workspace.** Running `ridl check` on a workspace member or
on a file inside a member, opening an editor on a member, or passing a member as
the `path` of the MCP tool `ridl_check` loads the workspace whose `members`
lists the member. The workspace root's `[lints]` table applies to the member,
and the member's own table is applied over it, as in a check from the root. The
`[defaults]` keys and `[imports]` behave the same way. The command reports only
the diagnostics of files under the member, except for a
[root release refusal](release-pin.md). Check from the workspace root to see
every member's diagnostics. A package that no workspace lists stays standalone,
and the search for a workspace stops at the first `[workspace]` manifest and at
a directory that holds `.git`.

**Language server configuration.** Edits to the root `[lints]` table take effect
through the
[root manifest reload contract](release-pin.md#editors-and-agent-tools). Edits
to a member's table take effect at the next workspace reload (a root `ridl.toml`
event) or a server restart. The language server publishes the diagnostics of
every loaded member, also when the editor is opened on one member.

## Where levels apply

Levels apply where diagnostics are reported to a person or an agent:

- `ridl check`, including the desk check against a baseline;
- `ridl build`, which stops before it writes any artifact when a lint is at
  `deny`;
- `ridlc check` and `ridlc build`;
- the language server;
- the MCP tool `ridl_check`.

Every other command reports the severities the emit sites chose: `ridl diff`,
`ridl test`, `ridl baseline`, `ridl lock`, `ridl vendor`, the MCP tool
`ridl_diff` and the MCP lookup tools. A lint at `deny` never makes one of them
fail. The text note that names the lint still appears in their output. A lint
that is `allow` by default is left out of their output, as it is everywhere
else.

## Allowing a lint on one declaration

A `[lints]` entry sets a level for a whole package. A lint directive allows one
or more lints on one declaration and everything inside it. It is a `//` line
comment:

```ridl
package lints.directive

// lint: allow unbounded-float -- the sensor reports the raw value unscaled
type RawTemperature: float
```

The comment text, after `//` and optional whitespace, is `lint:`, the word
`allow`, one or more lint names separated by commas, then `--` and a reason that
is not empty. Without the directive, the declaration above draws
`unbounded-float`. Only a `//` line comment is read. A `///` doc comment and a
`/* */` comment are not, even when the text starts with `lint:`.

A directive names a lint by its name, never by its code, and only `allow` is
accepted: a directive cannot set `info`, `warn` or `deny`.

**Scope.** A directive applies to one declaration, never to a range of lines.
The declarations are the carriers of a doc comment: a `type`, `const`, `struct`,
`enum`, `enumset`, `union`, `interface` or `service`; a field, an enum value, an
enumset bit, a union arm, an interaction, a parameter and a `reserved` entry;
and the rsdl `system`, `component`, `distribution`, `deployment` and `machine`
with their body lines. The scope is the declaration with its doc comment and its
members. A diagnostic is inside the scope when its primary span is.

- A directive on its own line applies to the next declaration. Only doc comment
  lines and other directive lines may come between them. A blank line may not.
- A directive at the end of a line applies to the first outermost declaration
  whose first token, not counting its doc comment, is on that line. After
  `struct Pose { x: m, y: m }` that is `Pose`. After one field, it is that
  field.

**Precedence.** A directive wins over the level that every `[lints]` table gives
the lint, `deny` included, and over the default level. The diagnostic is removed
from the report, as `allow` in `[lints]` removes it. An error is never removed:
an error code has no lint name, so no directive can name it.

**Where it applies.** A directive is read where levels apply (see
[Where levels apply](#where-levels-apply)): `ridl check`, `ridl build`,
`ridlc check` and `ridlc build`, the language server and the MCP tool
`ridl_check`. The other commands ignore directives. The formatter keeps every
directive on its declaration.

A lint that the entry point never raises is never reported as unused there.
`ridl check` raises RIDL-407 (`ordinal-changed`, with a baseline) and RIDL-156
(`podbuf-padding-order`), so a directive that names one of those is used or
unused only in `ridl check`. A build that selects a deployment and compares a
backend's `encodings` against the links raises RSDL-807
(`link-encoding-not-emitted`), so a directive that names it is used or unused
only in such a build, where a link of any declared deployment counts; a build
that selects no deployment or compares no backend, and every other entry point,
does not run that check. A build that emits Rust with a `[backend.rust]`
`encodings` list for a workspace with a system raises RSDL-808
(`component-not-attachable`), so a directive that names it is used or unused
only in such a build. The other entry points do not run those checks.

Two lints report the mistakes of directives. Both are `info` by default, and
`[lints]` sets their level:

- `unused-lint-directive` (TYPL-411) reports a name in a directive when no
  diagnostic of that lint has its primary span inside the scope. A lint that is
  `allow` by default, or `allow` in `[lints]`, still counts as raised when the
  check raises it, so a directive for it is used.
- `malformed-lint-directive` (TYPL-412) reports a `//` comment that starts with
  `lint:` and is not a valid directive: a word other than `allow`, an empty lint
  name or no lint name, a name that is not a lint name, no reason, or no
  declaration to apply to. A directive with no reason, with another word, or
  with no declaration allows nothing. A name that is not a lint name is ignored,
  and the other names of the same directive still apply. This includes a code,
  the name of an error, a retired lint name, and the names of these two lints: a
  directive cannot silence the report of its own mistake.

Neither lint is reported for a file of a remote unit, which is a dependency's
file: its author sees those reports in their own check.

## Mistakes in `[lints]`

A mistake in the table never stops a check. Each of these raises MANI-010
(`unknown-lint`, a warning) on the entry, and the entry is ignored:

- the key is not a lint name, which includes a diagnostic code written as a key
  (`RIDL-100 = "deny"`) and the name of an error code, which has none;
- the value is not a string;
- the value is a string other than `allow`, `info`, `warn` or `deny`, which
  includes a level with the wrong case (`"Deny"`);
- `lints` is not a table.

MANI-010 is itself a lint, so the table can set its level.

## The lints

| Lint                           | Code     | Default | Summary                                                                                                                |
| ------------------------------ | -------- | ------- | ---------------------------------------------------------------------------------------------------------------------- |
| `unused-import`                | TYPL-007 | warn    | unused import                                                                                                          |
| `unneeded-import-alias`        | TYPL-008 | warn    | import alias without an actual collision                                                                               |
| `unbounded-integer`            | TYPL-101 | warn    | `integer` without a range constraint                                                                                   |
| `unbounded-float`              | TYPL-102 | warn    | `float` without both a range and a `step`                                                                              |
| `unbounded-length`             | TYPL-103 | warn    | `string`/`bytes` without explicit bounds                                                                               |
| `no-init-value`                | TYPL-115 | info    | type has no derivable init value and no declared `= value`                                                             |
| `bound-above-transfer`         | TYPL-116 | warn    | `string`/`bytes` bound above what the largest payload of any kind can carry                                            |
| `old-match-keyword`            | TYPL-117 | warn    | `match` written for the pattern constraint keyword `matches`                                                           |
| `duplicate-reserved`           | TYPL-211 | warn    | duplicate `reserved` entry                                                                                             |
| `inconsistent-unit`            | TYPL-222 | info    | one field name used with different units                                                                               |
| `duplicate-shape`              | TYPL-224 | info    | duplicate declaration shape                                                                                            |
| `broken-doc-link`              | TYPL-401 | warn    | doc link or `@see` target that does not resolve                                                                        |
| `detached-doc-comment`         | TYPL-404 | warn    | blank line between a doc comment and its carrier                                                                       |
| `deprecated-without-reason`    | TYPL-405 | warn    | `@deprecated` doc tag without a reason string                                                                          |
| `missing-docs`                 | TYPL-406 | warn    | item without a doc comment                                                                                             |
| `misplaced-doc-comment`        | TYPL-407 | warn    | doc comment in a position that is not a carrier                                                                        |
| `unknown-doc-tag`              | TYPL-408 | warn    | doc tag other than `@see`, `@since`, `@deprecated` and `@labels`                                                       |
| `malformed-doc-tag`            | TYPL-409 | warn    | `@see` or `@since` with a missing or malformed value                                                                   |
| `doc-comment-style`            | TYPL-410 | allow   | doc comment written as `/** */`                                                                                        |
| `unused-lint-directive`        | TYPL-411 | info    | lint directive allows a lint that no diagnostic in its scope raises                                                    |
| `malformed-lint-directive`     | TYPL-412 | info    | malformed lint directive                                                                                               |
| `open-enum-without-values`     | TYPL-413 | warn    | open enum or enum set declares no value or bit                                                                         |
| `missing-timing`               | RIDL-100 | warn    | `signal` or `event` without a timing annotation                                                                        |
| `degenerate-timing-range`      | RIDL-108 | warn    | degenerate timing range `@[X..X]`                                                                                      |
| `missing-response-bound`       | RIDL-112 | warn    | `command` or `query` takes the default response bound                                                                  |
| `podbuf-padding-order`         | RIDL-156 | info    | struct field order wastes podbuf padding                                                                               |
| `error-typed-parameter`        | RIDL-304 | warn    | `error`-typed or result-union parameter on a `command` or `query`                                                      |
| `ensure-without-result`        | RIDL-305 | warn    | `ensure` clause that never references `result`                                                                         |
| `contract-error-name-in-enum`  | RIDL-307 | warn    | contract-error category name declared in an `error` enum                                                               |
| `named-result-union-in-query`  | RIDL-308 | warn    | named result union in query return position                                                                            |
| `query-named-like-mutation`    | RIDL-404 | warn    | query named like a mutation                                                                                            |
| `shared-error-type`            | RIDL-405 | info    | one `error` type shared across unrelated failure domains                                                               |
| `redeclared-envelope-metadata` | RIDL-406 | info    | payload struct re-declares envelope metadata                                                                           |
| `ordinal-changed`              | RIDL-407 | warn    | interaction, struct field, or union arm ordinal changed against the published baseline                                 |
| `low-cohesion-interface`       | RIDL-414 | info    | interface members form disconnected type-sharing groups                                                                |
| `lock-in-subdirectory`         | RIDL-416 | warn    | `interfaces.lock` in a subdirectory of a unit is not read                                                              |
| `unsupported-source-file`      | RIDL-417 | warn    | `.rxdl` or `.rmdl` file is not compiled: its profile is not supported                                                  |
| `redundant-provider-set`       | RSDL-409 | warn    | a `requires` resolves to a redundant provider set                                                                      |
| `unclaimed-backend-key`        | RSDL-804 | warn    | a backend key whose namespace no configured backend claims                                                             |
| `depth-below-bound`            | RSDL-805 | warn    | a declared `depth` is below `ceil(max / min)` for an event a covered link consumes                                     |
| `depth-underivable`            | RSDL-806 | warn    | an event whose contract bound is not derivable is consumed by a link with no declared `depth`                          |
| `link-encoding-not-emitted`    | RSDL-807 | warn    | a link of the selected deployment carries an encoding the emitted backend's `encodings` list does not name             |
| `component-not-attachable`     | RSDL-808 | warn    | a component uses an interface that has no generated Rust type, so the Rust crate has no attach table for the component |
| `unknown-manifest-key`         | MANI-005 | warn    | unknown manifest key                                                                                                   |
| `unknown-lint`                 | MANI-010 | warn    | `[lints]` entry names no lint, or its value is not a level                                                             |
| `vendor-source-not-loaded`     | MANI-018 | warn    | a source file under the root's `vendor/` is not loaded                                                                 |
| `member-ridl-version`          | MANI-027 | warn    | `ridl-version` in a member manifest is ignored                                                                         |

`unused-import` also reports an import of a declaration that the package does
not have, or that is `internal`; the message says which. `duplicate-reserved`
applies to the body of a struct, an enum, a union or an interface, and to the
inline shape of a service.

`vendor-source-not-loaded` (MANI-018) is raised in standalone mode only; a
workspace has no such warning.

`bound-above-transfer` (TYPL-116) reports a `string` bound above 16,256
characters or a `bytes` bound above 65,280 bytes, on the bound. Its message
names 65,280 bytes as the largest payload of any kind. It defaults to `warn`,
and a package can set it to `deny`. The limits are stated in
[ADR-0030](../decisions/ADR-0030-transfer-and-bound-limits.md).

`old-match-keyword` (TYPL-117) reports each `match` between the brackets of a
constraint, also where the clause draws an error of its own: FORM-101 after a
scalar range such as `[0..8`, or TYPL-226 on `bytes`, which takes no pattern.
The keyword is `matches`; `match` was its spelling before, and the compiler
accepts it for one release. Both spellings have the same meaning and give the
same output. `ridl fmt` rewrites every one in a file without a syntax error, and
an editor offers the same change as a quick fix. The next minor release removes
the old spelling and this lint. See
[typl §17.7](../specification/typl-language-reference.md#177-value-rule-expressions--deferred-to-the-family-expr-core).

`payload-above-ceiling` (RIDL-150) is retired, and its name is reserved: a
`[lints]` key that names it draws MANI-010 (`unknown-lint`) and is ignored. The
case it reported, a payload above the ceiling of its interaction's kind or with
no finite bound, is the error RIDL-157, which has no lint name and no level.
RIDL-157 reports a payload carried by an interaction that no `[limits]` entry
gives a limit, whose largest encoded size, in an encoding that the workspace
manifest enables, is above the default ceiling of the interaction's kind (3,840
bytes for a `signal` and an `event`, 16,128 for a `command` and a `query`,
65,280 for a `fixed`) or has no finite bound. It reads the encodings from every
`[backend.<name>]` table of the workspace manifest, as one set, and checks
FlatBuffers when that set is empty, which is the case for no table and for
tables whose `encodings` lists are all empty. It reports on the interaction that
carries the payload, so a type that no interaction carries is not reported. A
`fixed` is sized like every other kind. A `query` whose reply is a fallible
`T | E` is checked through both types, and the larger problem is reported.

`[limits]` in a unit's `ridl.toml` gives an interaction its payload limit, below
the default ceiling of its kind, or above it through a `[limits.interaction]`
entry. RIDL-151 (a payload above its declared limit or with no finite bound),
RIDL-152 (a `[limits]` entry that names no interaction of its unit) and RIDL-157
are errors, so they have no lint name and no level in `[lints]`. RIDL-151 runs
where an entry gives the limit; where none does, RIDL-157 applies, so an
interaction draws at most one of the two. The table and the codes are described
in the [CLI reference](cli-reference.md) and in
[ADR-0030](../decisions/ADR-0030-transfer-and-bound-limits.md).

The three codes are raised by `ridl check`, `ridl build` and the language
server, by one pass that sizes every interaction after lowering. The pass skips
a package that has an error that stops `ridl build` writing artifacts, or that
references a package that has one, and still reports on the other packages of
the workspace. An RSDL-7xx error does not count, because a build still writes
code after it. An error in a manifest skips the packages beneath that manifest.
The language server sizes the workspace under the encodings and the `[limits]`
tables that it loaded, and a file open outside the workspace under FlatBuffers
and the default ceilings. It publishes the diagnostics of a `[limits]` table
(RIDL-152 and MANI-022) for the `ridl.toml` that holds it, and reads the table
when it loads the workspace. Edits to root `[limits]` and `[backend.<name>]`
tables take effect through the
[root manifest reload contract](release-pin.md#editors-and-agent-tools). Edits
to a member's `[limits]` table take effect at the next workspace reload (a root
`ridl.toml` event) or a server restart.

`podbuf-padding-order` (RIDL-156) reports a struct whose declared field order
lays out in a larger podbuf head than the same fields sorted by descending
alignment, with declaration order kept among fields of equal alignment. The
message names both head sizes and the saving order. It runs only when a
`[backend.<name>]` table of the workspace manifest lists `podbuf` in its
`encodings`, and only in `ridl check`, because it reads the published baseline
and `ridlc` does not. A struct is released when a snapshot under
`.ridl/baseline/` (or under the `--baseline` path) declares it, and a released
struct is never reported, because its order is part of its wire format. With no
baseline, every struct is unreleased. The order is reported only when it is
strictly smaller than the declared order, so a struct that no order improves
draws nothing. The level is `info` by default.

Setting `ordinal-changed` to `allow` makes `ridl check --baseline` report
nothing for ordinal changes, so the baseline desk check no longer warns about
them.

`link-encoding-not-emitted` has a per-backend way to silence it, which the
`[lints]` level does not: a `[backend.<name>]` table that names no encoding — an
empty `encodings` list, or no `encodings` key at all — declares that the backend
emits no codec, and that backend's links are not compared. A backend with no
table at all is still compared. See [`ridl build`](cli-reference.md#ridl-build)
for the rule in full.

`component-not-attachable` (RSDL-808) is raised by `ridl build` when it emits
Rust for a workspace that declares a system, once for each component that uses
an interface with no generated Rust type. The generated `instances` module holds
a marker type with an attach table for a component only when every interface the
component provides or requires has a generated Rust type. When one has none, the
module holds no marker type for the component, and the warning names the
component and that interface. One kind of interface has no generated Rust type:
one that the Rust backend skips because its face cannot carry it, whether it is
declared with `interface` or is the inline body of a `service`. The backend
leaves a note named `__RIDL_NO_FACE_<Name>` in the generated file of its package
that gives the reason. A build whose `[backend.rust]` table names no `encodings`
does not raise it. To get the table, repair the reason in the note, so that the
interface gets a generated type. For a component that nothing attaches to from
Rust, set the lint to `allow`. Set it to `deny` to make it an error, which stops
the build before it writes any artifact, as for every other lint. See
[Generated code](generated-code.md#when-a-component-has-no-attach-table).

## How the design lints' levels were set

`inconsistent-unit`, `duplicate-shape` and `low-cohesion-interface` are
workspace design lints: each reports a property of the whole checked workspace
rather than of one declaration. Their default levels and thresholds were not
chosen by hand. Each check was run over the evaluation corpus under `evals/`,
three workspaces translated from public interface definitions, and every finding
was labelled, blind, by two labellers, one of them a rule-based script, with the
maintainer deciding every disagreement. A check's precision is the share of its
findings that the labels accept:

- at least 80 %: the lint defaults to `warn`;
- from 50 % up to 80 %: the lint defaults to `info`;
- below 50 %: the check does not ship as a lint.

A check with fewer than ten findings on the corpus defaults to `info` at most,
because the sample is too small for `warn`. A threshold, such as the number of
groups `low-cohesion-interface` reports from, is the least strict value whose
precision still meets the level; it is a constant beside the check and is not
set in `[lints]`. Two candidate checks, one on inconsistent abbreviations and
one on a package's number of dependencies, fell below the floor and are not
lints; the package coupling numbers stay available through the MCP tool
`ridl_metrics`.

The derivation tables, with the precision at every candidate threshold and the
recall against the corpus review rubrics, are in
[`evals/calibration/summary.md`](https://github.com/driftsys/ridl/blob/main/evals/calibration/summary.md);
the method, the outcome and the recall mapping are recorded in
[`evals/calibration/notes.md`](https://github.com/driftsys/ridl/blob/main/evals/calibration/notes.md).
A test pins the number of findings each design lint reports on each corpus
workspace, so a change that moves a count is visible in review.
