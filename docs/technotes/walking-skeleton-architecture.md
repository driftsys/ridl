# The RIDL Toolchain Architecture, as Built

This note is informative — it binds nothing. For the decisions behind these
choices, see [ADR-0008](../decisions/ADR-0008-e2-execution.md),
[ADR-0007](../decisions/ADR-0007-e1-execution.md),
[ADR-0004](../decisions/ADR-0004-implementation-sequencing-and-stack.md), and
[ADR-0002](../decisions/ADR-0002-module-system.md); for the requirements, see
[the landed record](../archive/roadmap-landed-record.md), for the typl toolchain
and the ridl interface layer. This note exists for whoever picks up the next
piece of work: it records the workspace map, the end-to-end pipeline, and the
seams a newcomer or the boundary-model implementer needs to know about — as they
actually landed in the merged code (the typl toolchain as PRs #107–#133, the
interface layer as PRs #136–#181), not as planned. Where it disagrees with an
ADR or the roadmap, the ADR/roadmap is normative and this note is stale.

The file has been rewritten as-built each time a layer landed. The first version
described the walking skeleton, which the filename still carries; the typl
toolchain rebuilt every part that version named, and the interface layer added
the interaction layer over it. The earlier versions remain in git history, and
the section
[What the typl toolchain closed from the first note](#what-the-typl-toolchain-closed-from-the-first-note)
records what happened to the open items of the first version.

## The workspace map

One Cargo workspace for the toolchain (`Cargo.toml`,
`members = ["crates/*", "xtask"]`, `exclude = ["examples", "freeze/generated"]`
— `examples/cabin` is a second, separate workspace, because one of its members
is written by `ridl build` and is not in git, and `freeze/generated` holds the
generated crates that the freeze check commits): every crate under `crates/`
with its directory named after it, and the `xtask` automation member at the root
(issue #180), which runs two generators, `codegen` and `descriptor-codegen`, and
the `calibrate` and `freeze` commands. The VS Code extension (`editors/vscode`)
is TypeScript and is not a workspace member.

The crates below arrived in three waves: seven from the typl spine, grown in
place by the interface layer; two more from the interface layer —
`ridl-backend-ts` and `ridl-diff`; and `ridl-mcp`, most recently. `ridl-rt`,
`ridl-loopback`, `ridl-rt-conformance`, `ridl-transport-ws` and `ridl-rt-timed`
landed after those three waves, from the runtime-library work rather than from
the typl toolchain or the interface layer, and are listed with the others
because a newcomer will look for them here. This list is not a standing count of
every crate the workspace holds — see `AGENTS.md` for that.

- **`crates/ridl-syntax`** — the surface layer, and the one grammar. A `logos`
  lexer over the full family token set; a hand-written recursive-descent parser
  producing a lossless rowan CST with recovery on broken input; and a typed AST
  generated from the grammar description `family.ungram` by
  `cargo xtask codegen` into `src/ast/generated.rs` — committed, with a drift
  test that regenerates and fails on divergence (ADR-0007 decision 1).
  `SyntaxError` carries a message, a stable code tag, and a `TextRange`;
  `ridl-core` maps it into the coded diagnostic model.

  The interface layer made lexing and parsing take a `Profile` (`keywords.rs`):
  `Profile::Typl` behaves exactly as the typl-only toolchain did, and
  `Profile::Ridl` additionally activates nine keywords — `interface`, `service`,
  `signal`, `event`, `command`, `query`, `fixed`, `require`, `ensure`. The
  grammar grew the interaction productions, the single general-form attribute
  block, and the guaranteed-subset expression grammar, all in the same
  `family.ungram` (renamed from `typl.ungram`) and all reaching the typed AST
  through the same generator.

  Two invariants hold for **both** profiles, and are what the next profile
  inherits: `parse(text, profile).syntax().text() == text` for every input,
  valid or broken; and the parser deliberately accepts more than the reference
  allows, leaving the narrowing to the checker.

- **`crates/ridl-core`** — three roles. (1) The salsa incremental database:
  `InputFile` (a `#[salsa::input]` of path + text) and the memoized `parse_file`
  query; editing a file's text through `set_text` re-parses that file alone. (2)
  The coded diagnostic model (`diag`): a `Diagnostic` value with a stable
  `DiagCode`, severity, message, primary `Span`, secondary labels, and optional
  fix-its, accumulated in a `Vec` and rendered to the terminal over
  `codespan-reporting`; the `TYPL-`/`FORM-`/`RIDL-`/`MANI-` namespaces live here
  as the single source of truth (ADR-0007 decision 2), one catalogue each,
  declared through the `diag_codes!` macro so a code and its catalogue entry
  come out of the same line (ADR-0008 decision 21). For the codes themselves,
  the `FORM-` and `MANI-` tables are in the family overview §7, the `TYPL-`
  tables in typl §16, and the `RIDL-` tables in ridl §16 — this note says where
  the namespaces live, not what is in them. Every Warning and Info row also
  carries a lint name, declared on the same catalogue line. `diag::sarif`
  projects a diagnostic list to a SARIF 2.1.0 log for
  `ridl check --format sarif`. (3) The "ns" core: `ridl.toml` manifest parsing
  (standalone + workspace modes, and the `[backend.<name>]` table that lists the
  encodings each backend emits), the package model with per-package `[imports]`
  (ADR-0007 decision 17), workspace loading, the lockfile, the content-addressed
  cache, and `ureq` fetch of uncompressed tar artifacts (ADR-0007 decision 12).
  `ridl.std` is embedded via `include_str!` (ADR-0007 decision 15). Filesystem
  discovery sits behind the `fs` feature and network fetch behind `fetch` (which
  pulls `ureq`, `sha2`, `tar` and implies `fs`), so the compiler crates build
  for `wasm32-unknown-unknown` with `--no-default-features` (ADR-0007 decision
  5). The `catalog_history` module reads and writes the `<unit>.catalogs` file
  that `ridl baseline` publishes: the catalog hashes of a unit's published
  baselines, newest first. It also reads and writes the `<unit>.interfaces`
  file, which holds the same per interface number. The pure `release.rs` module
  parses root release pins and compares numeric releases. Workspace loaders take
  the running release explicitly and refuse before source overlays, members,
  headers, lockfiles or remotes. One root manifest overlay is accepted before
  this check; other manifest overlays are unsupported. See
  [release pins](../book/release-pin.md).

  The `lint` module looks lint names up in the catalogue, defines the four
  levels (`allow`, `info`, `warn`, `deny`), holds the effective levels of each
  directory the loader resolved (`LintScopes`), and applies them to a diagnostic
  list (`apply_lint_levels`, which first removes every diagnostic a
  `// lint: allow` directive allows). Its `directive` submodule reads the
  directives of a parsed file (`directives_in`) and resolves the declaration
  each applies to; `report_lint_directives` raises TYPL-411 for an unused one
  and TYPL-412 for a malformed one, once per report, before the levels apply
  (ADR-0024 decisions 2, 18 and 19). The manifest parser reads the `[lints]`
  table of a package or a workspace manifest, and the workspace loader builds
  the scopes from it: the root's levels for the root directory, and the root's
  levels overlaid with a member's own table for each member directory. The
  levels are applied by the callers that report diagnostics — `ridl check`,
  `ridl build`, `ridlc check`, `ridlc build`, the language server and the MCP
  tool `ridl_check` — and not inside `ridl-sem`.

- **`crates/ridl-sem`** — the semantic passes, carved out of `ridl-core` at the
  start of the typl toolchain (ADR-0007 decision 4). `resolve` implements the
  ADR-0002 §5 reference order (workspace member → the package's own `[imports]`
  → the workspace `[imports]` → error; a package of a remote unit resolves
  through step 1, which sees the consumer's members and its own unit's packages,
  then its own `[imports]`, never the workspace `[imports]`; a qualified
  reference and a doc link apply the same visibility as an import) plus cycle
  detection, and applies the first-wins duplicate tiebreak — every later
  duplicate is TYPL-009 (ADR-0007 decision 6). A `service` declared with one
  `CamelCase` name is a symbol of its package, so it takes part in that
  tiebreak; its global name, the package name followed by the declared name, is
  the key of the workspace service catalog (`service_catalog` in `ridl-core`),
  which reports nothing, and the dotted form is RIDL-142 (ADR-0034). `check`
  lowers each resolved package to IR v2, lowering only the resolver's first-wins
  winner. Supporting modules: `scalar` (exact `BigRational` arithmetic for
  ranges, steps, and wire-width derivation — no `f32`/`f64` anywhere), `ucum`
  (the UCUM term grammar over a curated atom table, ADR-0007 decision 8), `init`
  (init-value derivation), `docs` (doc-comment handling), and `testgen`
  (proptest strategies and boundary/violation corpora derived from checked
  ranges, behind the `testgen` feature).

  The interface layer added four modules here and grew `check` and `resolve` to
  the interaction surface. `timing` resolves every signal and event to concrete
  microsecond bounds plus a mode and a default-applied flag, so "untimed" does
  not exist beyond the parser (ADR-0008 decision 12); its duration atoms are
  `us`, `ms`, `s`, `min`, `h` (ADR-0008 decision 16). `expr` type-checks a
  `require`/`ensure` clause against the guaranteed subset and rejects anything
  outside it with RIDL-306. `expr_eval` evaluates the same subset totally and
  exactly over arbitrary-precision rationals, with division by zero as the
  single defined fault — it is the engine behind `ridl test` today and a
  reference oracle later. `lint` is four advisory codes (RIDL-404, RIDL-405,
  RIDL-406, RIDL-308) run from `check_package` once lowering has finished, on
  the ordinary diagnostic channel. Each emits at its catalogue severity; a
  project changes that severity through the `[lints]` table, which
  `ridl_core::lint` applies after the check.

- **`crates/ridl-ir`** — the IR schema, compiled by `build.rs` with `protox` +
  `prost-build` (no system `protoc`). `proto/ridl/ir/` holds **`v2` alone**: the
  v2 lowering landed together with the removal of the v1 schema (ADR-0008
  decision 8), so the pre-cut field reservations v1 carried are visible only in
  v2's numbering. Range bounds, steps, init values, and timing bounds are
  canonical decimal strings — the schema has no float or double field — and
  derived wire widths ride alongside as enums (ADR-0007 decision 9). The crate
  renders three encodings of that schema — canonical protobuf JSON, prototext,
  and protobuf binary (ADR-0014). JSON goes through `pbjson`-generated serde
  impls; prototext goes through `prost-reflect` over a descriptor pool that
  `build.rs` writes to `OUT_DIR` and `lib.rs` embeds, from the same compilation
  that generates the types; binary needs neither. JSON is the form
  `ridl baseline` writes and `ridl diff` reads; `v2::load_ir_json` reads such a
  snapshot from a file, the only file I/O in the crate's library (ADR-0008
  decision 9). `ridl_ir::zero` holds the one definition of whether the value 0
  is legal for a type, which the Rust backend's FlatBuffers codec, the proto3
  model projection and `ridl-diff`'s classifier call (driftsys/ridl#598).
  `ridl_ir::catalog_hash` computes the catalog hash: SHA-256 over the protobuf
  binary of a reduced unit that holds the interfaces, their numbers and the
  types they reach (ADR-0014 decision 15). It is in this crate because three
  artifacts carry the hash — the codegen model's `Catalog.hash`, which the Rust
  backend writes into every generated `Interface::CATALOG`; the catalog
  descriptor, whose crate `ridl-descriptor` depends on `ridl-ir` when its own
  `std` feature is on (the default), wraps the hash as `ridl_descriptor::hash`,
  and copies the interface numbers from the IR in `ridl_descriptor::number`; and
  each `Region` of the lowered rsdl system, where `ridlc` embeds it
  (`embed_catalog_hashes`). `ridl_ir::codegen` holds the codegen request's
  deployment section: `lower_deployment` in `codegen/deployment.rs` is an
  emitter over the lowered system IR, and `codegen/bindings.rs` holds the table
  of transport binding overheads, whose one row is the `websocket` binding of
  the frame specification §11.1
  ([the codegen plugin design](../design/codegen-plugins.md), "The deployment
  section"). `codegen/uses.rs` holds `component_interfaces`, which derives the
  interfaces each component of the system provides and requires; the Rust
  backend emits the attach table and the `Provides` and `Requires` impls of each
  component marker from it. The attach table lists, beside each interface, one
  row per instance of its nested members, with the same role, in the (number,
  name) order of the catalog rows; the impls stay one per interface.

- **`crates/ridl-backend-rust`** — one IR v2 package to
  `Generated { rust_source }`. Rust is built as a `quote` token stream and
  formatted with `prettyplease`: it emits the codecs that the request's
  `encodings` option names, and the domain types only when the option is absent
  or empty; named scalar types become `#[repr(transparent)]` newtypes, and a
  domain struct carries no layout attribute. The interaction face it emits reads
  its encoding from its port: each generated type and function bounds its port
  parameter on `ridl_rt::port::Encoded` and takes every size through
  `P::Encoding`, so the face names no encoding itself. Codegen is total —
  failures return `GenerateError`, never panic. The former `interact.rs` and the
  extern-C header are gone:
  [ADR-0018](../decisions/ADR-0018-runtime-core-and-generated-surface.md)
  decisions 15 and 6 retract the interaction layer, restoring it in a second
  phase as a client and a server over `ridl-rt`, and drop C as a target.

- **`crates/ridl-backend-ts`** — the second backend, and the reason IR
  neutrality is a demonstrated property rather than a claim (ADR-0008 decision
  7). One IR v2 package to one TypeScript module: named scalars become branded
  types so nominal identity survives structural typing, U64/I64 widths brand
  `bigint` because a value past 2^53 has no exact `number`, structs become
  `export interface`s, unions become discriminated unions, and `internal`
  declarations become non-exported members. It depends on `ridl-ir` and nothing
  else.

- **`crates/ridl-backend-podbuf`** — the wire backend that writes the podbuf C
  header, `ridl build --emit podbuf`. It reads the podbuf layout from the
  codegen model, where `ridl_ir::projection::podbuf` computes it once, so it
  never applies the first-fit law itself. The header holds one head `struct` per
  type with the pad members written out, `_Static_assert` checks on every size
  and offset, the enum and union-tag constants, and accessors that read through
  the preamble's head size. A head of another package that a field lays out
  inline is defined again behind a per-type guard macro, so the headers of two
  packages can be included together. `tests/c_compile.rs` compiles the headers
  with the host C compiler and, with `clang`, for i686, AArch64 and ARMv8-R.

- **`crates/ridl-diff`** — the `ridl diff` engine. It compares two resolved IR
  v2 snapshots and reads **only** the IR, never source, so the comparison is
  honest against exactly what a backend sees. Two halves: `walk` says what
  structurally differs, emitting one `Change` per difference with a `Category`;
  `classify` says which direction it moved and settles the `Verdict`, so one
  structural category can carry opposite verdicts depending on direction
  (ADR-0008 decisions 9 and 14). The exit contract is 0 compatible, 1 breaking,
  2 error. Four matches over `Category` deny `clippy::wildcard_enum_match_arm`
  and `clippy::match_wildcard_for_single_variants`, which is why `just build`
  runs `just lint`: a new variant swept into a wildcard arm compiles and passes
  the whole test suite. `unit_verdict` restricts a report's verdict to one unit:
  the changes in the unit's packages and in the declarations its interfaces
  reach; `ridl baseline` and `ridl build` read it for the compatible catalogs.
  `compare_interfaces` in `interface_verdict.rs` does the same for each
  interface of a unit, paired by number, for the compatible interface hashes.
  `diff_refs_with_contexts` and `diff_workspaces_with_contexts` check
  independent historical scopes. `remote_inline.rs` attributes remote growth to
  old consumer paths, and compares each used remote declaration by the local
  rules, with missing-evidence issues kept separate from proved changes. The
  partial-report API preserves known per-unit judgments without affirming
  issue-affected units. Legacy shared-context entry points remain available. It
  re-exports the snapshot loader `load_ir_json` and its `LoadError` from
  `ridl-ir` (ADR-0008 decision 9).

- **`crates/ridlc`** — the pipeline as a library plus the plumbing binary.
  `compile` runs a single file end to end; `compile_workspace` runs the loaded
  package model (file, package directory, or workspace root) and is the library
  face the language server drives; it reads the remote units of the manifest's
  `[imports]` from `vendor/` at the manifest root, then the cache, and never
  fetches or writes `ridl.lock`. `run_check` and `run_build` add the remote-unit
  round trip: each remote unit is read from `vendor/` or the cache, or fetched,
  checked against its `tree` hash, loaded as a read-only dependency, and pinned
  in `ridl.lock` (`--frozen` never fetches). The packages of a remote unit reach
  the code backends and are generated, but no snapshot, catalog or lock entry
  owns them. `baseline_context.rs` captures the complete reached remote closure
  and verified pins, binds the local inventory by canonical fingerprints, and
  validates the versioned evidence. `diff_side.rs` loads source or snapshot
  sides without fetching or writing and supplies their separate contexts.
  `run_build_computing_with_context` captures evidence once from the successful
  compile for baseline/history callbacks; existing callback APIs remain.
  `run_build` also writes the selected artifacts: `<base>.rs`, `<base>.h`,
  `<base>.ir.json`, `<base>.ir.txtpb`, `<base>.ir.binpb`, and `<base>.ts`. The
  binary exposes `ridlc check` and `ridlc build`. The interface layer widened
  `WorkspaceOutput` with the checker's `resolutions` and the lowered `std_ir`,
  so a workflow crate does not have to restate the compiler's load-and-resolve
  loop (ADR-0008 decision 15). Both backends are ordinary dependencies here:
  `ridlc build --emit` offers `rust`, the three IR encodings of ADR-0014
  decision 4 (`ir-json`, `ir-text`, `ir-binary`), `typescript` and `proto`, so
  the second backend over one IR is reachable from the command line and not only
  from the corpus runner's snapshots. The two language emits are independent —
  each backend generates from the same IR on its own, and one that cannot render
  a package skips only its own artifact. `select_deployment` chooses the
  deployment that every codegen request of a build carries (`--deployment NAME`
  on `build`), and `tests/layout.rs` holds a test plugin that computes
  `examples/cabin`'s memory and socket layouts from that request alone.

  `check_design_lints` (`src/design_lints/`) is the last diagnostic pass of the
  workspace check. It reads every checked package at once and reports the design
  lints, such as shapes, units and interface cohesion. `ridl check` and
  `ridlc check` run it, and the language server calls the same function from its
  own analysis path. The [design lints record](../design/design-lints.md) owns
  the checks, their levels and thresholds.

- **`crates/ridl`** — the porcelain facade: `ridl check`, `ridl baseline`,
  `ridl build`, `ridl test`, `ridl fmt`, `ridl diff`, `ridl lock`, `ridl lsp`,
  `ridl mcp`, `ridl describe`, `ridl vendor` (in `src/vendor.rs`; the writer and
  the drift check are `write_vendor` and `check_vendor` in `ridl-core::vendor`),
  and `ridl init` and `ridl new` (the scaffolding in `src/scaffold.rs`), driving
  the `ridlc` command drivers, the `ridl-fmt` engine, the `ridl-diff` engine,
  the `ridl-lsp`/`ridl-mcp` libraries, and the `ridl-descriptor` verifier and
  JSON view (the plumbing/porcelain split of concept note §8.1). Everything the
  interface layer added to the CLI landed here rather than in `ridlc`, because
  `ridlc` stays a pure source→IR function — the minimal ISO 26262
  tool-qualification boundary (ADR-0008 decision 9). `ridl baseline` publishes
  one `<pkg-name>.ir.json` per package and one `<unit>.catalogs` and one
  `<unit>.interfaces` file per unit with an interface into `.ridl/baseline/`,
  plus separate `context.json` evidence. `baseline.rs` validates historical
  repair and manages staged publication, backups and rollback; `--reset-history`
  explicitly starts fresh history. The
  [CLI reference](../book/cli-reference.md#baseline-publication-and-recovery)
  owns retention and failure limits. `ridl build` reads those files to write
  each unit's lists of compatible catalogs and interface hashes into its
  descriptor and codegen model (`catalogs.rs`); `ridl check --baseline` is the
  desk-time ordinal-drift check over the snapshots; `property.rs` is the
  `ridl test` runner, which spends the range strategies on the contract plane.
  The package also exposes a `ridl-cli` library target. Its `toolchain/paths.rs`
  resolves roots and archive targets, `toolchain/selection.rs` owns inventory
  and schema-1 selection, and `toolchain/install.rs` owns verified publication,
  and `toolchain/uninstall.rs` removes a release. The `ridl toolchain`
  subcommands call that library; see the
  [toolchain directory record](../design/toolchain-directory.md).

- **`crates/ridl-fmt`** — the `ridl fmt` engine: CST-based and trivia-aware
  (comments are preserved and re-anchored), total (input with parse errors is
  returned untouched), and idempotent. It formats declarations in the typl, ridl
  and rsdl profiles with tight `name: Type` colons, two-space indentation and
  canonical brace bodies. Parameter lists, tuples, attributes, nested value
  lists and named service shape lists break at a default code width of 100
  Unicode scalar values. The layout renderer commits completed physical lines
  and resumes from a saved continuation when a construct needs to break,
  retaining the line prefix instead of rendering the whole declaration again.
  Unit tests compare it against the original renderer and bound rendering work
  for large nested tuples. The pure formatter takes explicit options; the
  default `editorconfig` feature supplies the separate path-based width reader.
  The CLI formats `.typl`, `.ridl` and `.rsdl` files and resolves
  `max_line_length` per file; the LSP resolves it from the document path and
  formats the buffer. Indentation settings are ignored. The book, worked example
  and baseline corpus have fixed-point tests using the compiler harness's mdBook
  parser.

- **`crates/ridl-rt`** — the `no_std` runtime library (a `std` feature, off by
  default, adds `task::block_on`, `task::noop_waker` and `task::flag_waker`, and
  the propagation hook of `trace`, over the standard library) that defines what
  a generated ridl package will link and a runtime will implement: identity,
  time and the envelope, samples, the payload traits, the interaction
  descriptors, the ports, the contract and transport errors and the two errors a
  generated face returns, the caller-side call table and waker registry a
  runtime keeps (`correlate`), and the traits a generated face implements for
  its fixed methods (`face`, driftsys/ridl#580, ADR-0021 decision 19) (ADR-0020
  decision 5), and, in a ninth module `trace`, the optional trace context a call
  or an event carries across a port (ADR-0021 decision 21) and, under `std`, the
  application's hook for it: `Propagation`, `AlreadySet`, `set_propagation` and
  `propagation` (ADR-0021 decision 22). It has no dependency in any feature
  combination and links no runtime: the store and the sans-IO session are
  `ridl-engine`'s, parked outside this repository. The payload codecs are
  generated by the Rust backend, not held here: FlatBuffers, proto3 and podbuf
  are built, over the shared helpers of the `flatbuffers`, `proto3` and `podbuf`
  modules each feature enables
  ([the podbuf codec record](../design/podbuf-codec.md) describes the last). See
  [the design record](../design/ridl-rt.md) and
  [ADR-0021](../decisions/ADR-0021-ridl-rt-0.1-api-and-release.md).

- **`crates/ridl-loopback`** — the in-process reference runtime, and the one
  runtime implementing `ridl-rt`'s ports in this workspace (ADR-0020 decision
  6). It carries values between a provider and a consumer in one program, over
  one store behind one lock, with a manual clock a test advances by hand by
  default, or the system clock or a supplied clock instead; it has no frame, no
  socket and no wire format. Without `node`, `ridl-rt` is its only dependency;
  `node` adds `ridl-descriptor` for deployment grants. It is typed by the
  encoding its ports carry: `Loopback<E>` and all six role handles implement
  `ridl-rt`'s `Encoded`, with FlatBuffers by default, and
  `Loopback::<E>::with_encoding(catalog)` names another. The Rust backend's
  round-trip tests build their generated face over it, and it runs the suite of
  `ridl-rt-conformance`. See [the design record](../design/ridl-loopback.md).

- **`crates/ridl-rt-conformance`** — the port contract tests, published with
  every crate whose manifest does not set `publish = false`, so that a runtime
  outside this repository can run them: each test is a function generic over a
  factory trait, which builds a runtime, makes a second event source, caller and
  handler on it, states the size of its call table, and supplies a hand-driven
  clock and a settlement fault injected once. A runtime runs the whole suite
  from its own tests with the crate's `suite!` macro, naming the extensions it
  implements — the three signal extensions, `EventRaiseAt` and `Wakeable` — and
  `trace` when it carries the trace context. The `identity` flag checks
  descriptor-based grants; `identity_debug` adds twins and listeners and
  requires the crate's `debug` feature. `ridl-loopback` runs these groups with
  `node` and `debug`, respectively.

- **`crates/ridl-rt-timed`** — the timing of signals and events on both sides of
  a port, a layer above `ridl-rt`'s port traits (ADR-0020 decision 6). Its
  provider side is described here; its consumer side (`ConsumeExt::consume`,
  `TimedConsumer`, `Update`) yields the samples and occurrences of an interface
  and of its nested instances and reports `Stale` and `Fresh` against the
  staleness bound of each signal, with the tolerance of the port added
  (`ConsumeOptions` replaces it for one consumer). `TimedExt::timed` wraps a
  port that is `Attached` and `Encoded`, and for events `EventRaiseAt` and
  `Clock`, and returns a `Timed` wrapper, which implements the same traits, and
  a `Timer`. The wrapper derives one timing plan per member from the member
  descriptors of the interface, holds a signal value, or queues an event that
  arrives inside its `min` window (or refuses it with `Busy` at `max_queue` or
  past `max` less the margin; the same holds for each nested instance in
  `Interface::NESTED`, with its own state per interface number), and the timer
  sends the held value when the window ends and the queued events one `min`
  apart, the first when the window ends. The timer runs on a thread
  (`spawn_thread`, `std`) or as a tokio task (`spawn`, `Timer::run`, feature
  `tokio`), and `signal_sink` and `event_sink` adapt one member to a
  `futures_sink::Sink` under that feature, and `signal_sink_in` and
  `event_sink_in` adapt one member of a nested instance. The core compiles with
  `no_std` and `alloc`; the producer side, the consumer side and the timed bind
  need `std`. A queued event is sent with `EventRaiseAt::raise_at` and the time
  of its raise, read from the inner port's `Clock`. The extension trait
  `TimedComponent` (`timed_publisher`, `timed_publisher_with` and
  `timed_publisher_with_margins`, with the error `TimedBindError`) binds a
  provider face of a component over a timed producer port from a
  `ridl_rt::attach::PortSource`, and returns the face, a clone of the wrapper
  and the timer, which it does not start. The generated crate does not depend on
  `ridl-rt-timed`, and there is no timed bind of a consumer face. See the crate
  documentation for the split-commit limit.

- **`crates/ridl-transport-ws`** — the WebSocket binding of the frame. A
  `no_std` codec for the frame (`frame`) and, under the default `server`
  feature, a blocking server: `serve` takes a connection the embedder accepted
  and a `Backend` made of `ridl-rt` ports, and runs one session on it. The
  server side of RFC 6455 is written in the crate, so `ridl-rt` is its only
  dependency outside the optional `descriptor` feature, which adds
  `ridl-descriptor`; the embedder binds the socket and chooses the thread. It
  serves the observe and call ports, applies the exact-match rule at `attach`
  unless the embedder gives it a member table with the compatible hashes, and
  keeps each settled response until its bound when that table gives one, the
  last 64 otherwise. `serve_selected` picks the backend from the catalog the
  client names in its `attach`. A second role, selected by the subprotocol
  `ridl-ws-v2-provider`, reverses the session: `serve_provided` and
  `serve_provided_selected` take a `ProvidedBackend` (`Providing<P>` over local
  `SignalWriter`, `EventSink` and `Handler` ports), consume what the WebSocket
  client provides and forward the calls to it. The `debug_gateway` example uses
  both roles to serve a loopback node to a listener and to a provider. Its tests
  run it against `tungstenite` as the client and over `ridl-loopback`. See frame
  specification §11.1 and [its design record](../design/ridl-transport-ws.md).

- **`crates/ridlc-gen-model`** — the reference codegen plugin, test-only and
  unpublished: `--emit codegen-model` as a process, over the backend contract
  `generate(CodegenRequest) → CodegenResponse` (ADR-0020 decisions 9 and 10). It
  reads one request from standard input and writes one response to standard
  output, through the same `ridl_ir::codegen::ModelBackend` the in-process host
  calls, and exists so that `ridlc`'s process host has a real executable to run
  under `just test`. See [the design record](../design/codegen-plugins.md).

- **`crates/ridl-lsp`** — the language server; see the LSP section below.

- **`crates/ridl-mcp`** — the MCP server behind `ridl mcp` (ADR-0005 Layer B):
  nine read-only tools for workspace checks, explanations, declarations,
  interactions, references, dependencies, design metrics and compatibility
  comparisons. `ridlc::compile_workspace_with` applies unsaved overlays through
  the shared loader; source-mode `ridl_check` retains `ridlc::check_source`.
  Diff-side loading is shared with the CLI through `ridlc::load_diff_side`. The
  `ridl_diff` tool uses the same checked side-specific comparison as the CLI;
  missing historical evidence is an error for explicit podbuf judgments. Results
  use canonical IR JSON and the compiler's JSON diagnostics, without writes or
  remote fetching. It uses `tokio` for the stdio transport and blocking compiler
  work; see [below](#the-lsp-overlay-design) for the LSP's separate overlay
  design. The tools as built are in
  [the design record](../design/mcp-workspace-tools.md) and the decisions in
  [ADR-0025](../decisions/ADR-0025-workspace-aware-mcp-tools.md).

- **`packages/ridl-transport-ws`** — the TypeScript client of the WebSocket
  binding, `@driftsys/ridl-transport-ws`, for Deno and the browser. It is the
  consuming side of a frame session: it opens one WebSocket offering the
  subprotocols `ridl-ws-v3`, `ridl-ws-v2` and `ridl-ws-v1`, sends `attach`,
  `subscribe`, `unsubscribe`, `read`, `request` and the stream forms of a
  streamed reply, and applies the consumer's rules that need no catalog. Its
  `provide` function is the reversed role: it offers only `ridl-ws-v2-provider`
  and publishes signals, raises events and answers requests for an instance of a
  machine. Its one dependency is `@driftsys/ridl-runtime`, and
  `.github/workflows/npm-release.yml` publishes it to npm on a `v*` tag. It
  carries a payload as bytes and does not decode it. `packages/` is not a Cargo
  workspace member and holds TypeScript only; Deno builds and tests it
  (`just ts-check`, `just ts-e2e`, and `just ts-browser-e2e` in CI), at the
  version `.deno-version` pins. The version in its `deno.json` follows the
  workspace version. See [its design record](../design/ridl-transport-ws-ts.md).

- **`packages/ridl-runtime`** — `@driftsys/ridl-runtime`, for Deno, Bun, Node
  and the browser: the loader of the wasm codec module, and the runtime that
  generated TypeScript imports. `loadCodec` takes a `URL`, a `Response` or
  bytes, compares the module's catalog hash with the one the caller expects, and
  returns a codec whose `verify` calls the module's `ridl_verify`. The package
  also holds `ConstraintError` and the helpers behind the generated `make<Name>`
  constructors and the utf8 check of `encode<Name>` (`length.ts`,
  `well_formed.ts`, `step.ts`), the types of the signal checks (`checks.ts`) and
  the stream adapters. It also holds the port interfaces `Caller`,
  `SignalReader`, `EventSource` and `StreamCaller` that the generated client
  classes bind to, `CallError`, and the call helpers the generated methods use
  (`checkCatalog`, `encodeRequest`, `decodeReply`, `decodeSample`,
  `decodeOccurrence`, `initSample`). It has no dependency, and
  `.github/workflows/npm-release.yml` publishes it to npm on a `v*` tag. Deno
  builds and tests it (`just ts-check`, `just ts-npm-check`), and the version in
  its `deno.json` follows the workspace version.

- **`evals/`** — the public corpus of translated upstream definitions, the
  calibration records and the eval tasks that set the design lints' levels. It
  is not a workspace member and holds no crate; see
  [`evals/README.md`](../../evals/README.md).

- **`skills/`** — the `ridl-authoring` agent skill, Markdown only. The VS Code
  extension and the editor release package it, and
  `crates/ridl/tests/skill_gates.rs` checks it against the compiler.

- **`editors/vscode`** — the VS Code extension: an LSP client plus TextMate
  grammars for `.typl`, `.ridl` and `.rsdl`, built with npm/tsc.
  `toolchainSelection.ts` validates resolver subprocess results;
  `workspaceClients.ts` owns per-root client lifecycles; `extension.ts` wires
  document and manifest events, scoped routing and the window MCP definition.
  See
  [editor module ownership](toolchain-distribution.md#editor-toolchain-selection)
  and [ADR-0036](../decisions/ADR-0036-workspace-toolchain-pins.md).

- **`xtask`** — `cargo xtask codegen`, the typed-AST generator over
  `family.ungram`, and `cargo xtask descriptor-codegen`, which generates
  `ridl-descriptor`'s accessors with planus:
  `crates/ridl-descriptor/src/generated.rs` from
  `crates/ridl-descriptor/schema/catalog.fbs`, and
  `crates/ridl-descriptor/src/deployment/generated.rs` from
  `crates/ridl-descriptor/schema/deployment.fbs`.

  `cargo xtask calibrate` dumps the design lints' findings over `evals/` and
  derives the calibration summary ([`xtask/README.md`](../../xtask/README.md)).

  `cargo xtask eval` runs the eval tasks under `evals/tasks/` on Claude Code, on
  Codex and, with `--host copilot`, on Copilot CLI, with and without the skill
  under `skills/`, scores and judges each run, and writes the results under
  `evals/results/`
  ([`evals/README.md`](../../evals/README.md#running-the-eval-tasks)).

  `cargo xtask freeze update` writes the dumps of the frozen surfaces under
  `freeze/`, and `cargo xtask freeze check`, which `just freeze-check` runs,
  compares them with their baselines (ADR-0029,
  [`freeze/README.md`](../../freeze/README.md)).

  Run `cargo xtask descriptor-codegen` after every schema edit. The xtask test
  `committed_generated_accessors_match_the_schema` fails while the committed
  file is stale. The schema is append-only: add fields at the end of a table,
  never remove or reorder one.

## The end-to-end pipeline contract

```text
single .typl/.ridl file | package directory | workspace root
  -> load      Workspace { packages, imports }      ridl-core   manifest + package<->directory law
  -> parse     Parse { GreenNode, errors }          ridl-syntax salsa-memoized per InputFile, per Profile
  -> resolve   Resolution { symbols, diagnostics }  ridl-sem    ADR-0002 §5 order
  -> check     ir v2 Package + diagnostics          ridl-sem -> ridl-ir types   (lint runs at the end of check)
  -> generate  Rust source + C header               ridl-backend-rust
               TypeScript module                    ridl-backend-ts
```

Every stage emits coded `Diagnostic` values, concatenated in pipeline order
(load, parse, resolve, check, backend). The package-scoped passes stamp spans
with a `FileId` local to the package's file list; `remap_diagnostics` rewrites
them onto the caller's `SourceMap` before rendering. One diagnostic value maps
to several forms: to the terminal via `codespan-reporting`, to JSON or SARIF for
`ridl check --format`, and to `lsp_types::Diagnostic` via the LSP's `convert`
module.

Two consumers hang off the IR rather than off the pipeline: `ridl-diff` reads
two `.ir.json` snapshots, and `ridl test` reads the checker's resolution plus
the lowered IR. Neither re-parses anything.

## The LSP overlay design

`ridl-lsp` is built on `lsp-server` — a synchronous loop, with no async runtime
of its own. Dispatch is strictly sequential; a `$/cancelRequest` is honored by a
cancelled-set check before each dispatch, and salsa's own cancellation applies
once queries run off-thread.

The workspace's first async runtime arrived later, with `crates/ridl-mcp` (built
on `tokio`, behind `ridl mcp` — see the workspace map above). It does not reach
`ridl-lsp` or any crate but `ridl` itself; `ridl` links `tokio` only to build
the one runtime `ridl mcp` blocks on, and `wasm-check` does not build the `ridl`
crate at all, so `tokio` never reaches the wasm32 target either.

`ridlc::compile_workspace` is a cold, from-disk compile, so the server does not
drive it per keystroke. Instead it loads the workspace initially — at
`initialize` from the client's root folder, or, when the client sent no root or
that load failed, at the first `didOpen` of a file with a `ridl.toml` at or
above it — holds the `Workspace` handle plus a map of file path → `InputFile`,
and on `didOpen`/`didChange` calls `set_text` on the existing salsa input — the
editor buffer overlays the disk state. A file opened from outside the loaded
workspace becomes its own overlay input in a synthetic single-file package.
Every recompute then goes through the memoized `parse_file` / `resolve_package`
/ `check_package` queries, so editing one file re-checks only the package that
file belongs to. Root `ridl.toml` buffer events and watched disk changes reload
that state while preserving open source text. Release refusals suspend analysis
and publish the root manifest diagnostic; see
[release pins](../book/release-pin.md).

`convert.rs` is the single bridge between compiler coordinates (byte-offset
`TextRange` into UTF-8 text) and LSP coordinates (UTF-16 line/character
positions), via a per-file `LineIndex`. Features shipped: published diagnostics,
quick-fix code actions derived from diagnostic fix-its, hover (units and
ranges), goto-definition, find-references, completion, rename with prepare
support, and inlay hints (field ordinals and unit expansion). The interface
layer taught all of them `.ridl` — interaction hovers, resolved timing, and
interaction ordinals in the inlay hints. Whole-document formatting runs the
`ridl-fmt` engine on the open buffer: one edit that replaces the document, no
edit when the buffer is already canonical, and a `null` result when it has parse
errors. In an `.rsdl` file, hover, goto-definition, find-references,
prepare-rename and rename dispatch to `rsdl.rs`, which reads what a reference
names from the checked system model rather than from a typl symbol lookup, and
completion offers the rsdl slots. Three cases still take the typl path there: a
doc link, an import line, and a declared interface, whose references and rename
are the ridl ones once `rsdl.rs` has found its symbol.

## What the typl toolchain closed from the first note

The first version of this note named cross-seam facts for the typl toolchain to
handle deliberately. All are closed:

1. **The `ridl-sem` split is done.** The resolver and checker moved out of
   `ridl-core` into `crates/ridl-sem` (ADR-0007 decision 4).
2. **The `SourceFile` name collision is resolved by rename.** The salsa input is
   `InputFile`; the only public `SourceFile` is the AST root
   `ridl_syntax::ast::SourceFile` (ADR-0007 decision 4).
3. **The coded `Diagnostic` model replaced the plain error structs.** The old
   `ResolveError`/`CheckError` types and the string-flattened offsets are gone;
   every diagnostic carries its code and span end to end (ADR-0007 decision 2).
4. **The duplicate-declaration tiebreak is first-wins everywhere.** The resolver
   flags every later duplicate with TYPL-009 and the checker lowers only the
   surviving first declaration (ADR-0007 decision 6).

## References

- [ADR-0008](../decisions/ADR-0008-e2-execution.md) — the interface-layer
  execution decisions this note assumes.
- [ADR-0007](../decisions/ADR-0007-e1-execution.md) — the typl execution
  decisions this note assumes.
- [ADR-0004](../decisions/ADR-0004-implementation-sequencing-and-stack.md) — the
  stack these choices refine.
- [ADR-0002](../decisions/ADR-0002-module-system.md) — the module semantics the
  resolver implements.
- [`docs/archive/roadmap-landed-record.md`](../archive/roadmap-landed-record.md),
  Epics 1 and 2 — the stories this architecture satisfies.
- `docs/archive/2026-07-18-e1-typl-tooling-spine-plan.md` and
  `docs/archive/2026-07-19-e2-ridl-interface-layer-plan.md` — the archived
  execution plans.
