# ridl-mcp

The RIDL MCP server (ADR-0005 Layer B): `ridl mcp` serves the Model Context
Protocol over stdio with nine read-only tools. It is a thin consumer of the
shared compiler crates — the same parser, resolver, and checker `ridl check` and
`ridl lsp` use.

## Install

`ridl` must be on `PATH`:

```sh
cargo install --path crates/ridl
```

Installer scripts, `install.sh` and `install.ps1`, exist at the repository root
and download the binary from the newest `editor-v*` GitHub Release.

## Tools

Every tool returns structured content with an output schema, plus the same JSON
in a text content block. Wrong requests return `isError: true` with an
actionable message. A compiler panic returns an MCP internal error.

Pass the workspace root (the directory that holds its `ridl.toml`) as `path`. A
package directory, a source file or a `ridl.toml` is also accepted. A file with
an extension other than `.typl`, `.ridl` or `.rsdl`, or with none, is a tool
error, except a `ridl.toml`, and a `.rxdl` or `.rmdl` file in a package
directory; the same holds for a source side of `ridl_diff`. Relative paths
resolve against the server's working directory. A path inside a workspace member
loads the whole workspace that lists the member, so sibling imports resolve, and
`ridl_check` reports only the diagnostics of files under the member, except that
a root release refusal is always reported.

Optional `overlays: [{path, source}]` replace unsaved text inside the loader.
Paths match by canonical parent plus file name. One overlay may replace the root
`ridl.toml`; other manifests are unsupported. Source overlays accept `.typl`,
`.ridl`, `.rsdl`, `.rxdl` and `.rmdl` files. A `.rxdl` or `.rmdl` overlay in a
package directory draws the warning RIDL-417 (`unsupported-source-file`) and is
not compiled. A lone `.rxdl` or `.rmdl` file as `path` is a tool error. A new
file is accepted in an existing loaded package directory; create its directory
first. Empty text is valid. An overlay outside the loaded workspace, in a hidden
directory or separate package root, or for another file in single-file mode is a
tool error. Tools never write files or fetch remote imports.

A root [release refusal](../../docs/book/release-pin.md) stops workspace
analysis before sources or remote imports are read. Path-mode `ridl_check`
returns only the root diagnostic and its value span, including from a member
path. Metrics and the five name/dependency lookup tools return a tool error with
the refusal code and message. Source-side `ridl_diff` returns the existing error
with structured diagnostics. `ridl_explain`, source-text-only `ridl_check` and
snapshot diff inputs remain available. A root manifest overlay is checked before
any source overlays. Tool names and input/output schema structures are
unchanged; the `OverlayInput` descriptions now document root manifest overlays.

Workspace results carry `workspace: {root, errors, warnings, notes}`. Locations
are `{path, start, end}` with 1-based `{line, column}` and an exclusive end. The
range is the declared name. Fields and interactions use their enclosing
declaration's location; standard declarations have null locations.

### `ridl_check`

Input: either `path` and optional `overlays`, or `source` with `profile`
(`typl`, `ridl`, `rsdl`). Both or neither mode, a missing source profile, or a
profile with a path is a tool error.

Result: `{diagnostics, workspace}` in path mode, `{diagnostics}` in source mode.
Diagnostics use `ridl_core::diag::to_json`: `code`, `severity`, `lint`,
`message`, `span`, `labels` and `fixes`. `lint` is the lint name, present only
when the code is a lint. Path mode applies the workspace's `[lints]` levels
before the diagnostics are serialized; source mode gives every lint its default
level. A span carries `path`, `start` and `end`; labels carry `message` and
`span`; fixes carry `label`, `replacement` and `span`. A workspace with
diagnostics is a successful tool result.

**What this tool shares with `ridl check --format json <file>`, and where it
differs.** The CLI prints a bare diagnostic array; the tool wraps that array.
Source mode checks one standalone file against embedded `ridl.std`, including
the rsdl system checks. Its spans use `input.typl`, `input.ridl` or
`input.rsdl`. For a standalone file without a manifest or imports, source mode
agrees with the CLI except for those paths and the wrapper. Path mode reports
the same diagnostic objects as the CLI for the overlaid tree, except for CLI
operations that need the network, the `ridl.lock` write or the baseline:

- the fetch and the `ridl.lock` write: the tools read a remote unit of the
  `[imports]` as `ridl check --frozen` does, from `vendor/<key>/` at the
  manifest root when `ridl.lock` pins a `tree` for the URL and that directory
  exists, and from the cache otherwise. A URL with no `ridl.lock` entry is
  MANI-103, with a message that names `ridl check` as the fix; a pin that
  neither `vendor/` nor the cache holds is MANI-104, with a message that names
  `ridl check` and `ridl vendor`; a vendored tree that does not match its `tree`
  is MANI-107; and an entry written before the `tree` hash existed is MANI-108;
  MANI-102, the hash mismatch of a fetch, is never reported, and MANI-101 only
  for a URL in `[imports]` that is not a fetchable `http(s)` URL, which needs no
  fetch to see;
- the check against `.ridl/baseline`: RIDL-407 and the rename hint on RIDL-409.
  Use `ridl_diff` with `old: "<root>/.ridl/baseline"` and `new: "<root>"` to
  compare the baseline explicitly.

A cached remote unit is loaded as the CLI loads it: the consumer's import
resolves, the unit's Errors are reported with the unit name, and its Warnings
and Infos are dropped. Path loading and overlay failures are tool errors.

### `ridl_explain`

Input: `code`, an exact case-sensitive diagnostic code such as `TYPL-002` or
diff category word such as `payload_changed`. No workspace path is needed.

Result: `{kind: "diagnostic", code, severity, summary, lint, default_level}`
from the binary's catalogue, where `lint` is the lint name and `default_level`
its default level (`warn` or `info`), both present only when the code is a lint,
or `{kind: "diff_category", category, text}` from `ridl_diff::explain`. Unknown
inputs are tool errors naming FORM-, TYPL-, RIDL-, RSDL-, MANI- and saying that
diff category words are also accepted.

### `ridl_resolve`

Input: `path`, optional `overlays`, `name` and optional `from` package. A
canonical `pkg.Name` selects directly. A bare name searches workspace packages
and `ridl.std`; with `from` it resolves through that package's symbols,
including import aliases.

Result: `{name, package, kind, visibility, location, workspace}`, plus `alias`
when an import alias was used. Kinds are `type`, `const`, `struct`, `enum`,
`enumset`, `union`, `interface`, `service`; visibility is `public` or
`internal`. A service reports its declared name, its package and its declaration
location; its visibility is always `public`.

No match is a tool error with up to ten sorted canonical suggestions containing
the input, ignoring case. Ambiguity lists every match and directs the caller to
`pkg.Name` or `from`. An unknown package or unavailable checked IR is a tool
error; the latter directs the caller to `ridl_check` on the same path.

### `ridl_describe_type`

Input: `path`, optional `overlays`, `name`, optional `from`, resolved as above.
Result: `{declaration, package, location, workspace}`. `declaration` is a
complete non-interface IR `Decl` in canonical protobuf JSON, as in `.ir.json`
snapshots. Lookup errors are the same as `ridl_resolve`; an interface or service
is a tool error naming `ridl_list_interactions`.

### `ridl_list_interactions`

Input: `path`, optional `overlays`, `interface`, optional `from`. Result:
`{interface, interactions, location, workspace}`. The interface header carries
`name`, `package`, `doc`, `labels`, `deprecated`, `number`, `provisional`.
Interactions are canonical IR declarations in source order: `signal`, `event`,
`command`, `query`, `fixed`, or a `reserved` tombstone. Payloads, returns,
parameters, timing, ordinals and contracts retain the IR's fields. Lookup errors
are the same as `ridl_resolve`. An inline-shape service is accepted by declared
name, global name or import alias; its header uses the global service name. A
list-form service is a tool error naming its interfaces to query separately.
Other declarations are tool errors.

### `ridl_references`

Input: `path`, optional `overlays`, `name`, optional `from`. Result:
`{target, references, workspace}` with canonical `target` and each reference
`{package, declaration, kind, interaction, location}`. `kind` is `declaration`,
`interface`, `service` or `component`. The walk includes nested type references,
pattern constants, enumset backing enums, interface references and inline
service interactions. Standard declarations are not walked.

For a constant, the tool also reads the source, because the IR names a constant
only where a `matches` clause uses a regex constant. A use is a name in a type
or field init, a signal init, a range bound or step, a length bound, an array or
map count, a `matches` pattern, the value of another constant, or a `require` or
`ensure` clause. A name in a clause is not a use when a parameter of the same
interaction, or in a `require` a signal of the interface, has the same name, or
when the name is `result`. An import alias counts as a use of the imported
constant.

For an enum, the tool also reads the source of contract clauses, where the base
of an enum member access counts as a use, including through an import alias. A
parameter or, in a `require`, a signal of the same name hides the enum. In an
`ensure`, `result` is the return value and hides an enum of that name.

An attribute value of an `.rsdl` file is carried as text and is not a use. For
every target, a doc link is not a use.

Two limits apply to a workspace with errors. When a package declares a name
twice, a use in the dropped declaration is reported on the kept one, or not at
all where the file of the dropped declaration holds only such duplicates. A
service declared with an old-form name (RIDL-142) is not reported, for any
target.

References are reported once per `(declaration, interaction)` pair. Repeated
fields without an interaction yield one result; two interactions using the same
target yield two results. A service target adds no component uses: offers and
inline requires are not reported. Service references use the service name and a
null location. Lookup errors are the same as `ridl_resolve`.

Declared components in the lowered rsdl system count as references when they
require a named interface. Inline requirements are covered by their service;
offers, links, routes and implicit components do not add references. Component
references have null interaction and location. If rsdl files were read but no
system was lowered, workspace notes say that rsdl uses were not counted and
recommend `ridl_check` on the same path.

### `ridl_dependencies`

Input: `path`, optional `overlays`, optional `package`. Result:
`{packages, workspace}`. Each package carries `name`, `imports` (manifest import
names from the member manifest's `[imports]` only, excluding the workspace
root's shared `[imports]`), sorted `depends_on` (other IR-referenced packages,
excluding `ridl.std`) and sorted `dependents` (workspace packages referencing
it). A `package` filter returns one package. An unknown package is a tool error
listing the available packages. This tool reports the graph; it does not lint
cycles or unused imports. Required named interfaces add dependencies from each
declared component's package to the interface's catalog. The system's package
also depends on the packages of its declared member components. A package of a
remote unit that the load read is listed as a node like a member package. The
graph keeps qualifiers that name unresolved packages, or remote packages the
load did not read, outside the workspace. When the loaded workspace contains
`.rsdl` files and no system was lowered, the workspace carries the same
no-system note as `ridl_references`.

### `ridl_metrics`

Input: `path`. Result: `{packages, interfaces, workspace}`. Each package has
`name`, `fanIn`, `fanOut`, `instability` and sorted `dependsOn`. Dependencies
use the same references and rsdl component uses as `ridl_dependencies`, filtered
to workspace targets. External qualifiers and `ridl.std` do not contribute, and
neither does a package of a remote unit: the tool reports the workspace's own
packages and interfaces only, so a remote package has no entry and a reference
into one adds to no count (`ridl_dependencies` keeps it as a node). Instability
is `fanOut / (fanIn + fanOut)`, or `null` when both counts are zero.

Each declared interface has its canonical `name`, total `members` count and
`groups` of members connected by directly shared named types. Primitives and
`ridl.std` types do not connect members; members without a remaining named type
are omitted from groups but count toward `members`. Group members are sorted;
groups follow their earliest member in source order. Packages and interfaces are
sorted by name. Metrics have no threshold and remain available regardless of
lint levels. This tool reads saved source through the common snapshot loader and
takes no overlays.

### `ridl_diff`

Input: `old`, `new`, optional `overlays` and `encodings`. Each side accepts
source paths, `.ir.json` files or snapshot directories, using the CLI's loader.
Overlays apply to the new source side only and are refused for snapshots.
Result: the object `ridl diff --format json` prints, including `verdict` and
`changes`, with the standard IR and separate per-side contexts, as the CLI
supplies them. Each source side uses its own compiled remotes; each snapshot
directory uses its own retained evidence. With `podbuf` in `encodings`,
`podbuf_inline_append`, `podbuf_remote_inline_growth` and `podbuf_width_change`
are breaking; without it, compatible. With `flatbuffers` in `encodings`,
`flatbuffers_width_change` is breaking; without it, compatible. With `proto3` in
`encodings`, `proto3_width_change` is breaking; without it, compatible.
`strict_enum_append` is breaking for every encoding list. Missing or unusable
inline evidence for an explicit podbuf comparison is a request error with
repair/reset guidance. Load failures are tool errors with the CLI's message. A
source side that does not compile returns `isError: true` with structured
`message` and `diagnostics`; the message identifies the old or new side. The
diagnostics retain their full JSON shape.

## Host configuration

### Claude Code

Add to the project's `.mcp.json` (or run `claude mcp add ridl -- ridl mcp`):

```json
{
  "mcpServers": {
    "ridl": { "command": "ridl", "args": ["mcp"] }
  }
}
```

The `ridl-authoring` skill is attached to each editor release as
`ridl-authoring-<version>.zip`; unpack it into `~/.claude/skills/` or into a
project's `.claude/skills/`.

### Codex

Add to `~/.codex/config.toml`:

```toml
[mcp_servers.ridl]
command = "ridl"
args = ["mcp"]
```

Unpack the `ridl-authoring-<version>.zip` skill of an editor release into
`~/.codex/skills/`.

### GitHub Copilot in VS Code

Installing the RIDL VS Code extension registers `ridl mcp` with VS Code
automatically, through `vscode.lm.registerMcpServerDefinitionProvider`. The
extension needs VS Code 1.109 or newer. No manual configuration is needed. The
extension also contributes the `ridl-authoring` skill to GitHub Copilot.

A user who is not using the extension configures it manually instead: install
`ridl` on `PATH` as above, then add it as a server the same way the Claude Code
or Codex sections above do, in whichever place your version of VS Code keeps its
MCP server list.
