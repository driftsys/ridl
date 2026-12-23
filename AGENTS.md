# AGENTS.md — RIDL

RIDL is a family of languages for modeling component-based reactive systems:
**one platform, four languages, one grammar, one intermediate representation.**
A shared vocabulary layer (`typl`) plus three description languages over it
(`ridl`, `rmdl`, `rsdl`), sharing one toolchain and one IR. ADR-0012 retired
`uxdl` as a family member and gave `ridl` a boundary model instead.

This repository holds the specifications, the architecture decision records
(ADRs), the implementation roadmap, and the compiler workspace: twenty-three
crates under `crates/` — `ridl-syntax`, `ridl-core`, `ridl-sem`, `ridl-ir`,
`ridl-descriptor` (the schemas, accessors and verifiers of the catalog and
deployment descriptors), `ridlc`, `ridl`, `ridl-lsp`, `ridl-mcp`,
`ridl-backend-rust`, `ridl-backend-ts`, `ridl-backend-proto`,
`ridl-backend-flatbuffers`, `ridl-backend-podbuf` (the C header of the podbuf
layout), `ridl-diff`, `ridl-fmt`, `ridl-rt`, `ridl-loopback`,
`ridl-transport-ws` (the WebSocket binding of the frame), `ridl-rt-timed` (the
producer-side timing of signals and events, the bind of a provider face of a
component over a timed port, and a consumer that reports staleness),
`ridl-rt-conformance` (the port contract tests any runtime runs, published for
runtimes outside this repository), and `ridlc-gen-model` and `ridlc-gen-rust`
(the reference codegen plugins, test-only) — plus `xtask` at the root,
`packages/` (the TypeScript packages; `packages/ridl-transport-ws` is the Deno
and browser client of the WebSocket binding, and `packages/ridl-runtime` loads
the generated wasm codec and holds the port interfaces and call helpers of the
generated client classes), the `editors/vscode` extension, `skills/` (the
`ridl-authoring` agent skill, which the extension and the editor release
package), `evals/` (the public corpus, the calibration records and the eval
tasks for design evaluation, which `cargo xtask eval` runs, outside the
published crates and the book), and `examples/`, whose worked examples are
compiled and run by the test suite rather than being prose. The typl v0.1
toolchain (epic E1), the ridl interface layer over it (epic E2) and rsdl's
checks, lowering and `ridl diff` at the system (epic E6) are built; the boundary
model (epic E3) is sequenced in the roadmap, and `rmdl` stays a Proposed draft
with no implementation. See `docs/technotes/walking-skeleton-architecture.md`
for the as-built map.

**Start from the map for your task, then read what the task touches.**

- `docs/technotes/walking-skeleton-architecture.md` — the as-built map of the
  workspace: which crate owns what. Read it before a code change in `crates/`.
- `docs/specification/ridl-family-overview.md` — the map of the specifications:
  the doctrines, the decision ledger, the open questions. Read it before editing
  a specification or an ADR; its footer lists the sections to update when a
  reference changes.
- `docs/specification/family-general-form.md` — the three declaration shapes,
  the nine surface invariants, the attribute model. Read it before changing the
  grammar, the parser, an attribute, or `ridl-fmt`.
- `docs/specification/{typl,ridl,rsdl}-language-reference.md` — read one before
  changing that language's parser, checks, or lowering; read
  `docs/specification/expr-core-specification.md` before changing expression
  evaluation. rmdl and rxdl have references but no implementation.
- `docs/decisions/` — the ADRs. `docs/decisions/README.md` summarises each one;
  the record's own `## Status` is authoritative for its status and amendments.
  Read the record itself before the matching work:
  - ADR-0002 — before changing packages, imports, visibility, the manifest, or
    the resolver and lockfile.
  - ADR-0005 — before building agent-facing tooling: `ridl-mcp`, `ridl-lsp`, or
    a skill.
  - ADR-0035 and `docs/design/authoring-skill.md` — before changing the
    `ridl-authoring` skill, its gates, or the eval runner's tasks or scoring.
  - [ADR-0036](docs/decisions/ADR-0036-workspace-toolchain-pins.md) and
    `docs/design/toolchain-directory.md` — before changing workspace release
    pins, toolchain selection or installation, or editor per-root clients.
  - ADR-0008 — read its `## Status` before editing it.
  - ADR-0009 (toolchain pin and gate parity) and ADR-0010 (CLI conventions) —
    bind every contributor and every subcommand.
  - ADR-0011, ADR-0012 and ADR-0015 — before changing the language surface.
  - ADR-0037 — before changing the nested interface member: its rules, its lock
    keys, its diff verdicts or its refusal by a generator.
  - ADR-0038 — before changing what is generated for a nested member: the emits
    that accept it, RIDL-168, its catalog rows, its Rust face, its TypeScript
    client (with `docs/design/ts-codec-table.md`), `Interface::NESTED` or its
    attach table rows.
  - ADR-0013 (codegen backend scope, _proposed_), ADR-0014 (the IR's encodings)
    and ADR-0016 (the pinned name transform) — bind every backend.
  - ADR-0017 decision 1 — before writing another wire backend; `generate_with`
    is the API every later wire backend inherits.
  - ADR-0018 (_proposed_) — before writing anything about what a backend emits.
    In ADR-0018 `ridl-rt` names the engine; everywhere else it names the
    library.
  - ADR-0019 decision 8 — before changing what the FlatBuffers backend emits for
    a declaration that is not a struct or a union.
  - ADR-0020 (_proposed_) — before writing a backend, a runtime library, or the
    codegen plugin protocol; read its **Documents amended** table first.
  - ADR-0021 and `docs/design/ridl-rt.md` — before changing `ridl-rt` or
    anything that consumes it.
  - `docs/design/ridl-transport-ws.md` — before changing `ridl-transport-ws`.
  - ADR-0022, `docs/technotes/rsdl-implementation.md` and
    `docs/design/deployment-descriptor.md` — before changing the IR's system
    artifact, the `ridl build` contract, `ridl diff`, or the deployment
    descriptor.
  - ADR-0023 and `docs/design/interaction-face.md` — before extending the Rust
    backend's interaction face; its decision 6 before changing what the face
    emits for a call.
  - ADR-0024 and `docs/book/lints.md` — before adding or renaming a warning or
    info diagnostic code, changing the `[lints]` table, or changing which
    commands apply lint levels.
  - ADR-0025 and `docs/design/mcp-workspace-tools.md` — before changing a tool
    of `ridl-mcp`, its input or output schema, `tools.json`, or the overlay
    loader.
  - ADR-0026 and `docs/book/documenting.md` — before changing doc comments:
    their carriers, links, tags, the doc lints, the IR's doc fields,
    `ridl_ir::rules`, or how a workspace member finds its root.
  - ADR-0027 and `docs/design/design-lints.md` — before adding a design lint,
    changing the level or the threshold of one, or changing the corpus, the
    calibration records or an eval task under `evals/`.
  - ADR-0028 and `docs/book/generated-code.md` — before changing what a backend
    renders in a generated doc comment, or the doc fields of the codegen
    `Model`.
  - ADR-0031 and `docs/design/podbuf-codec.md` — before changing the podbuf
    layout in `ridl-ir`, the podbuf codec of the Rust backend,
    `ridl-backend-podbuf`, the `podbuf` module of `ridl-rt`, RIDL-153 to
    RIDL-156, or the podbuf rules of `ridl diff`.
  - ADR-0029, `docs/book/stability.md` and `freeze/README.md` — before changing
    a frozen surface, a dump under `freeze/`, `freeze/surfaces.toml`, or the
    freeze check in `xtask/src/freeze.rs` and `xtask/src/freeze/`.
- `docs/ROADMAP.md` — the forward plan: the two steps it structures from the
  2026-09-12 re-scope's release scope (step 1, rsdl finalized plus the Rust
  runtime and codegen; step 2, TypeScript and the codegen plugin system), the
  parked blocks with the observation that reopens each, and the milestone
  summary. What has already shipped is in
  `docs/archive/roadmap-landed-record.md`. Read it before planning or picking up
  a story.

These are living records. A decision that changes one is recorded there directly
— don't silently diverge from it.

## The family

    typl   type language                 — data: types, ranges, units, constants
    ridl   interface description         — interactions at every boundary: system,
                                           person, world (ADR-0012)
    rmdl   model description             — behaviour: functions + reactive models
    rsdl   system description            — architecture: components, wiring, deployment

Dependency lattice: `typl ← {ridl, rmdl} ← rsdl`. typl is the only standalone
member; rsdl is the apex.

## Commands

    just fmt             reformat connective tissue with prim
    just check           lint gate — prim fmt --check + prim lint (no writes)
    just toolchain-check the running toolchain is the one rust-toolchain.toml pins
    just deno-pin-check  .deno-sha256 names the version in .deno-version and holds
                         a SHA-256 for every target ./bootstrap downloads
    just gate-parity     CI invokes every member of just build, and the members
                         of build match the expected list in the recipe
    just install-check   first runs the ignored local-HTTP toolchain installation
                         test unconditionally, then tests install.sh and, where
                         pwsh is installed, install.ps1 against a fixture release
                         (dry run, versioned layout and empty completion marker,
                         byte-identical PATH copy, bare and tag version forms,
                         offline reuse, preserved damage,
                         checksum refusal, platform roots and paths with spaces,
                         relative root refusal, removal of old script stages,
                         a failed `mv`, flat ridlc and historical ridl installs);
                         it also runs scripts/verify-deno-zip.sh against a
                         temporary pin file: a matching zip passes, and a
                         different zip, an absent target and a malformed pin
                         each fail. The recipe
                         requires permission to bind a local TCP listener
    just fmt-check       cargo fmt --all --check (no writes; repair with cargo fmt --all)
    just book-check      mdbook build on a copy of docs/ and of the
                         examples/**/*.rs and examples/**/*.ridl sources —
                         catches a SUMMARY.md mdBook cannot parse, a
                         {{#include}} that does not resolve, an include whose
                         anchor has no ANCHOR or no ANCHOR_END in its file,
                         and a chapter file SUMMARY.md names that mdBook
                         creates instead of reporting as missing (mdBook exits
                         0 on the last three, so four checks read the log, the
                         rendered output, the included anchors, and the copy's
                         file list)
    just link-check      every relative Markdown link resolves, over every
                         tracked .md — book-check cannot do this, because
                         mdBook exits 0 on an unresolved relative link
    just doc-path-check  every docs/ file path named in a tracked file
                         resolves — the bare paths link-check cannot see, in
                         prose, in an inline code span, and in a source
                         comment. A directory citation ending with / has
                         to be a directory; a path with no extension and no
                         trailing slash (docs/book) has to be a file or a
                         directory.
                         Skips docs/archive/, docs/wip/ and CHANGELOG.md,
                         where such a path records what was true when it was
                         written (the changelog is generated from commit
                         history)
    just story-id-check  no story id (`E16.5`, `E2.8b`), no plan name
                         (`epic E11`, `stage K3`, `lane M`, `E2 task 9`) and
                         no bare epic name (`E2`, as in "the E2 plan") in a
                         tracked file under crates/, xtask/, examples/,
                         editors/vscode/src/, packages/, docs/book/,
                         docs/design/ or docs/technotes/, nor in a
                         docs/specification/ file that the book includes —
                         names file:line for each match. The ROADMAP, the
                         backlog, the ADRs, the rest of the specifications,
                         docs/archive/ and docs/wip/ may hold ids
    just freeze-check    every committed dump under freeze/ matches the
                         regenerated one, and no line of a dump at its
                         baseline ref is missing now (the baseline refs are
                         in freeze/surfaces.toml; repair a stale dump with
                         cargo xtask freeze update). It also fails on a row
                         whose surface is not in the `required` list of
                         surfaces.toml, on an unknown or repeated name there,
                         and with --release on a required name without a row
    just compile         compile the Rust workspace (--locked)
    just test            run the Rust workspace test suite (--locked), and
                         ridl-descriptor's tests with its default
                         features off, and with only dedup on; ridl-rt without
                         default features and with all features; ridl-loopback
                         with node (conformance dev-dependencies enable ridl-rt
                         debug) and with debug; ridl-rt-conformance
                         with debug; ridl-rt-timed without default features
                         and with all features; ridl-transport-ws with
                         descriptor; and the docstore server tests, after
                         generating its Rust API and catalog
    just test-backend    the first of the four parts of test, which CI runs
                         as parallel jobs: ridl-backend-rust's tests
    just test-cli        ridl-cli's and ridlc's tests
    just test-rest       the tests of every other workspace member
    just test-features   the feature-set runs and the docstore server tests
    just lint            workspace clippy --all-targets -- -D warnings, plus
                         ridl-rt with all features; ridl-loopback library alone
                         with node and ridl-rt debug off, all targets with node
                         (conformance dev-dependencies enable ridl-rt debug),
                         and all targets with debug; ridl-rt-conformance with debug,
                         ridl-rt-timed without default features and with all
                         features, and ridl-transport-ws with descriptor
    just wasm-check      cargo check for wasm32 with --no-default-features,
                         and ridl-descriptor with its default features off,
                         and with only dedup on, for a
                         target with no standard library, and with its
                         features on for wasm32, and the ridl-transport-ws
                         codec (default features off) for wasm32 and for
                         thumbv7em-none-eabihf; cargo check -p ridl-rt
                         --no-default-features --features debug
                         --target thumbv7em-none-eabihf; and cargo check
                         -p ridl-rt --all-features for wasm32; and cargo check
                         -p ridl-rt-timed --no-default-features --target
                         thumbv7em-none-eabihf
    just compat-check    build and test the packaged ridl-rt and
                         ridl-rt-conformance crates as edition
                         2021 with the rust-version in crates/ridl-rt/Cargo.toml
                         and as edition 2024 with the rust-toolchain.toml pin,
                         check both crates' LICENSE files, build the packaged
                         ridl-loopback, ridl-transport-ws (with its default
                         features on, off, and with its descriptor feature),
                         ridl-rt-timed (default features, none, and all
                         features; its manifest must set the same
                         rust-version and edition 2021),
                         ridl-ir and ridl-descriptor at that rust-version, and
                         check the crate ridl build emits for examples/cabin
                         (built with rustc, with only the std feature on), and
                         for the veh-cluster corpus and the nested-face corpus
                         (each built with cargo, every feature on and default
                         features off; each manifest must set edition 2021
                         and that rust-version) as edition 2021
                         with the same rust-version, the first cell of the
                         codegen build matrix (ADR-0021 decision 10)
    just demo            generate examples/cabin's crate with ridl build and run
                         the program that links it — each round trip's value
                         is matched, and a missing one or a non-zero exit
                         fails; it also checks that no planus crate and no
                         prost crate is in the generated crate's dependency
                         graph, and that the
                         generated crate, and one generated from the
                         veh-cluster corpus, check with their default features off
                         for thumbv7em-none-eabihf, a target with no standard
                         library, and with their default features on for
                         i686-unknown-linux-gnu and
                         aarch64-unknown-linux-gnu, so that the podbuf layout
                         assertions are evaluated for a 32-bit and a 64-bit
                         target; the program also encodes, verifies and decodes
                         one value through the generated podbuf codec and fails
                         unless it reports `podbuf round trip: 21.5`; it also
                         binds a `Publisher` and a `Client` through the
                         generated component markers over a `PortSource` of the
                         same loopback, sends one temperature through them and
                         fails unless it reports
                         `component bind round trip: 33`; a second program,
                         `examples/cabin/timed`, binds a `Publisher` through
                         `Climate::timed_publisher` of `ridl-rt-timed` over the
                         same kind of source, runs the timer on a thread of its
                         own, sends two temperatures through the face,
                         reads them back through a client, checks that the
                         second does not arrive before one period, joins the
                         timer thread
                         (a watchdog ends the program after 60 s) and
                         fails unless it reports `timed bind round trip: 47`;
                         the corpus crate is also linted with clippy,
                         with its default features and with them off for that
                         target, under -D warnings, so any diagnostic fails
                         it, dead_code included; a third crate, generated
                         from crates/ridlc/tests/corpus/rust-shapes, is linted
                         the same way and also with only validate-pattern on,
                         and with wasm-exports for wasm32-unknown-unknown;
                         a fourth crate, lint_nested, generated from
                         crates/ridlc/tests/corpus/nested-face into
                         examples/cabin/generated-nested (interfaces and an
                         inline service that nest interface members, and a
                         system whose components provide and require them),
                         is linted with its default features and with them
                         off for thumbv7em-none-eabihf; nothing links it;
                         every generated crate is
                         also linted as edition 2024 under -D warnings (the
                         third in each of those configurations, and
                         lint_nested also with its default features off for
                         thumbv7em-none-eabihf), checked
                         for the 32-bit and the 64-bit target, and
                         checked with cargo fmt --check, and built with
                         cargo doc, denying
                         rustdoc::broken_intra_doc_links and
                         rustdoc::private_intra_doc_links.
                         examples/cabin is its own
                         cargo workspace, outside this one, and carries the fmt
                         and clippy checks for its consumer and its timed bind
                         program, which --all over
                         this workspace cannot reach
    just ts-check        in packages/ridl-runtime and packages/ridl-transport-ws,
                         with Deno:
                         deno fmt --check, deno lint, deno check for Deno
                         and against the DOM library, the unit tests under
                         tests/, and deno publish --dry-run. The Deno version
                         is pinned in .deno-version, and the SHA-256 of its release zips in
                         .deno-sha256
    just ts-e2e          build the ridl-transport-ws examples loopback_server
                         and debug_gateway_fixture (with descriptor), then run
                         the package's Deno e2e/deno_test.ts and
                         e2e/provide_test.ts against them respectively; then
                         generate the docstore codecs, build its Rust server,
                         and run its typed TypeScript byte, named-chunk and
                         duplex checks.
                         Needs Deno, flatc at the version in .flatc-version and
                         the wasm32-unknown-unknown target
    just cabin-ws-demo   generate cabin's crate, its TypeScript codec module and
                         its FlatBuffers schema with ridl build, run flatc
                         over the schema, check the
                         format and lint of examples/cabin/server and build it,
                         build cabin's wasm codec (wasm32 cdylib), lint,
                         type-check and test the generated TypeScript
                         codec modules of the fixtures under
                         crates/ridl-backend-ts/tests/fixtures/ against
                         flatc's output (_codec-ts-check; its instances,
                         codec-global-types and ctor cases build no codec
                         module and run no flatc), run the unit tests of the
                         check (check_test.ts),
                         then run the Deno program of examples/cabin/web,
                         which binds the generated CabinClient to a session over
                         the server: it sends setLevel with 30 and with 51, calls
                         average and fails unless the reply is 40 (the mean, rounded
                         down), then watches the temperature signal through the
                         client, which registers the signal checks and verifies and
                         decodes each payload. The program fails
                         unless every value is inside [-40..85], every
                         received value is 1 to 63 steps ahead of the previous
                         one on the ring of the 126 values (85 is followed by
                         -40; a repeated value is ignored), 85 is reached by
                         such a step, and -40 is seen after 85 (the first
                         sample counts for neither bound). Before it connects,
                         the program checks that the codec accepts 20 and
                         rejects -41 and 86 with the range rule.
                         The program's session has a bound of 10 s on connect
                         and subscribe.
                         Needs Deno and flatc at the version in .flatc-version
    just ts-browser-e2e  build the ridl-transport-ws example loopback_server,
                         then run the package's end-to-end test in a headless
                         Chromium-family browser (RIDL_BROWSER names one).
                         Runs in CI; not a member of build, so a
                         contributor's build needs no browser
    just cabin-browser-demo
                         the generation and server build of cabin-ws-demo,
                         then the same codec self-test, session bound, calls
                         (setLevel twice, average replying 40) and
                         temperature check through the client in a page that a
                         headless browser opens (RIDL_BROWSER names one);
                         needs Deno, flatc and a Chromium-family browser.
                         Runs in CI; not a member of build, for the same
                         reason as ts-browser-e2e
    just fuzz TARGET [SECONDS]
                         run one cargo-fuzz target of fuzz/ (proto3_verify,
                         flatbuffers_verify, podbuf_verify, descriptor_verify,
                         frame_decode) for SECONDS (default 60), with the
                         nightly that fuzz/rust-toolchain.toml pins. fuzz/ is
                         its own cargo workspace outside this one. Not a member
                         of build and not run in CI; fuzz/README.md says how a
                         crash becomes a regression test on stable
    just ts-npm-check    build packages/ridl-runtime and packages/ridl-transport-ws
                         into npm packages with dnt, verify the built manifest and tarball,
                         install a tarball in a temporary directory (the
                         transport's script installs the runtime's tarball too),
                         and import the package by name from Node. Needs deno, node and npm
                         on PATH and network access. Not a member of pre-push.
                         .github/workflows/npm-release.yml publishes the
                         packages to npm on a v* tag
    just build           toolchain-check + gate-parity + deno-pin-check + install-check +
                         fmt-check + book-check + link-check + doc-path-check +
                         story-id-check + ts-check + freeze-check + compile +
                         test-backend + test-cli + test-rest + test-features +
                         lint + wasm-check + compat-check + demo +
                         ts-e2e + cabin-ws-demo + ts-npm-check + check — the full local gate: every member
                         ADR-0008 decision 11 names, the four CI checks
                         ADR-0009 brought back to this side, and
                         doc-path-check, story-id-check, freeze-check, demo,
                         ts-check, ts-e2e, cabin-ws-demo and ts-npm-check, which postdate
                         both
    just lint-commits    git std lint over the commits on top of a base branch
                         (BASE defaults to main; CI passes the PR base branch)
    just pre-push        lint-commits, toolchain-check, gate-parity, check and
                         ts-check; skips every other member of build, fmt-check
                         and the documentation checks included (the pre-commit
                         hook formats Rust, TypeScript and the connective tissue;
                         CI runs the rest) — wired as the pre-push hook, which
                         skips it on a push of tags only
    just verify          lint-commits, then build — run before a PR
    just book            serve the mdBook docs locally
    just book-build      render the book to ./book — what CI publishes to Pages
    just vscode-verify   compile, test, and package the VS Code extension as a
                         generic and a linux-x64 VSIX, with a placeholder
                         binary, and check each archive and the skill archive
                         that package-skill writes
    just package-vsix    compile the extension, then vsce package (optional
                         vsce-target)
    just package-vscode  build ridl for this machine and package the extension
                         (local testing)
    just release         on a main commit whose ci passed: freeze check
                         --release, git std bump --no-commit, release-sync, a
                         lockfile, derived-pin and identity-fixture check, then the release
                         commit and the v and editor-v tags, all local
    just release-sync    update the version pins git std bump cannot write
    just release-push    push main, wait for ci on the release commit, then
                         push the two tags
    just install         ./bootstrap — toolchain, git hooks, gate requirements

Full recipe set: `justfile`. The toolchain conventions come from
driftsys/git-std (commits, versioning, hooks) and driftsys/prim
(connective-tissue formatting).

**The justfile is the single definition of every gate command.**
`.github/workflows/ci.yml` installs tools and then invokes these recipes; what
remains in the workflow is tool installation and job plumbing, never a gate
command. Adding a check means adding a recipe, adding it to `build`, adding its
name to the `expected` list in the `gate-parity` recipe, and adding
`run: just <recipe>` to the workflow — `just gate-parity` fails until the last
two of those are done. When CI needs a variant of a check, give the recipe a
parameter and pass it (as `commit-lint` does with `just lint-commits <base>`);
do not write a second copy of the command into the workflow (ADR-0009).

`gate-parity` covers only the members of `build`. `verify`, `lint-commits`, and
`pre-push` are outside its reach, which is where the workflow and the justfile
last drifted apart unnoticed — check those by reading when you touch any of
them.

## Conventions

- The `ridl-core` loaders take the running release explicitly. A root release
  refusal (MANI-024 through MANI-026) returns an empty workspace and only the
  root diagnostic before source overlays, members, lockfiles or remotes. The
  root manifest overlay is read before this check. `docs/book/release-pin.md`
  documents the compatibility rule and command coverage.
- **Conventional Commits**, linted by git-std against `.git-std.toml` — types
  and scopes are enumerated there. Never push directly to `main`; use a PR.
- **Every crate lives at `crates/<crate-name>/`** — the directory name equals
  the crate name. `xtask` at the root is one exception; `crates/ridl/`, whose
  manifest names its package `ridl-cli` because `ridl` is already an unrelated
  crate on crates.io, is the other — the compiled binary and every doc mention
  of the command still say `ridl`, only the crates.io publish identity differs.
  A new crate adds its own scope to `.git-std.toml`, which is an explicit list,
  not path-derived (issue #180).
- **prim owns the connective tissue** (Markdown/JSON/YAML/TOML) — it honors
  `.editorconfig` only, no per-tool config. `.primignore` is the escape hatch
  for files that must stay byte-exact.
- **`prim lint` enforces Markdown content rules at its floor tier** — the 12
  always-on defect rules (a broken in-document anchor, an undefined reference, a
  malformed table, and the like — not cross-file link resolution, which
  `just link-check` covers); this repo does not opt into prim's strict
  (convention) tier. prim has no autofixable content rules yet — `prim fix` is
  currently identical to `prim fmt` — so a floor-tier finding is repaired by
  hand.
- **Every `ridl`/`typl`/`rsdl` fenced block in `docs/book/` is compiled** by
  `crates/ridl/tests/book_examples.rs`, and must draw no diagnostic its fence
  does not name — nor name one it does not draw. The harness leaves TYPL-406
  (`missing-docs`) out of a block whose fence does not name it, so that an
  example can leave items undocumented. A verified block declares its own
  `package` and is a whole file; a fragment is marked `` ```ridl,ignore ``; a
  deliberate diagnostic is marked `` ```ridl,allow=<CODE> ``. Package names are
  book-wide, and the book is one workspace, so it holds exactly one `system`
  fence (RSDL-601). Extraction uses `pulldown-cmark` with mdBook's exact option
  set (`MDBOOK_OPTIONS`), so a fence anywhere mdBook reads one _in that file_ is
  verified — do not replace it with pattern matching, and do not widen the
  options. **The one exception is `{{#include}}`**, which the harness does not
  expand: fences inside an included file are not compiled. That is what keeps
  the eight Language reference chapters — thin wrappers over
  `docs/specification/` — out of the harness. A fence you want verified must sit
  in a `docs/book/` file directly. See `CONTRIBUTING.md`, "Writing examples in
  the book".
- **Diagnostic codes written in Markdown are checked only in part.** The
  catalogue drift check (issue #189) scans `.rs` sources only. Tests check the
  lint table of `docs/book/lints.md` (`book_lints.rs`), the diagnostic tables of
  the typl, ridl and rsdl references (`crates/ridlc/tests/corpus.rs`), the
  `FORM-` and `MANI-` tables of the family overview (`ridl-core`'s `diag.rs`),
  and that each `allow=<CODE>` fence marker of the book names a code its block
  draws (`book_examples.rs`). A code cited elsewhere in `docs/` is not checked.
- **The book describes the system as built.** The one runtime in this workspace
  is `ridl-loopback`, which runs in process, is reached only from a test or a
  program that links it, and is not reachable from anything the CLI emits (the
  section "The face is emitted by `ridl build`" of
  `docs/design/interaction-face.md` says what the CLI does emit). The crate
  `ridl-rt-timed` adds opt-in producer-side signal coalescing, refresh, strict
  periodic ticks, event throttling, an event queue cap and a drop of queued
  events past their TTL over a port, a queued event sent with its raise time, a
  bind that gives a provider face of a component such a timed port
  (`TimedComponent`), and a consumer side that yields what a port publishes and
  reports `Stale` and `Fresh`; no runtime applies them by itself. So prose about
  delivery, other timing behaviour, or provider-side contract enforcement is
  still describing the specification — say so where it appears.
- **Prose — comments, commit messages, docs, PR descriptions — is plain and
  literal**: no idioms, no figures of speech. Technical terms and acronyms stay
  as they are.
- **Shipped docs and rustdoc do not name stories, stages or epics** (`E16.5`),
  because status lives in `docs/ROADMAP.md` and the issue tracker, and a
  reference to a story goes stale when the story lands. State what the code does
  now; when a gap is real, link its tracking issue (`driftsys/ridl#N`). State a
  fact once, in the record that owns it, and link to that record from elsewhere
  instead of restating it. `just story-id-check` enforces the first rule for
  dotted story ids and for the plan names `epic E<n>`, `stage <Letter><n>[a-z]`,
  `lane <Letter>` and `E<n> task <n>`.
- Documents are prose, in Markdown, under `docs/`. The specs read as one system:
  doctrines are indexed once in the overview, cited from each reference — keep
  that discipline when editing.

<!-- git-std:bootstrap -->

## Post-clone setup

Run `./bootstrap` after `git clone` or `git worktree add`.
