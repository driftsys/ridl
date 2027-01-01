# The codegen plugin system

The backend contract `generate(CodegenRequest) → CodegenResponse`, its two
hosts, and the reference plugin — as built. The binding choices are
[ADR-0020](../decisions/ADR-0020-third-encoding-runtime-layering-and-plugin-system.md)
decisions 8 to 12 (lower once; one contract; two hosts, the process host in this
release; the parity test, as amended 2026-09-22; the IR stability policy first),
[ADR-0014](../decisions/ADR-0014-ir-encodings.md) decision 9 as amended (the
canonical encoding is canonical protobuf JSON) and
[ADR-0010](../decisions/ADR-0010-cli-conventions.md) (the flags). The rules the
request is written under are
[the IR specification](../specification/ir-specification.md) §3 (what canonical
fixes), §6 (the compatibility rule) and §7 (versioning, and the two fields a
request leads with). The reasoning behind the model the request carries is
[the codegen model design note](../archive/2026-09-22-codegen-model-design.md).
This record implements three rules: the parity test runs over the Rust backend,
not the TypeScript one; the request carries the model, never the raw IR; and the
plugin never touches the filesystem.

**What is built and what is not.** The contract, the in-process host over every
in-tree backend, the process host, the `--plugin` flag and the two reference
plugins are built, and both parity tests run under `just test`. The **Rust
backend** reads the lowered model, so it reads the request's model, options and
artifact base and never the raw IR, and is run as a plugin, `ridlc-gen-rust`;
the parity test over it is the exit test of the plugin split. The other four
in-tree backends — TypeScript, proto3, FlatBuffers and the podbuf C header —
still read the raw IR through `RawIr` and are not plugins; each waits to be
ported. The TypeScript backend's codec file, `<base>.codec.ts`, is written from
the request's model only ([the codec table record](ts-codec-table.md)). §6 says
what each parity test proves.

## 1. Where the code is

| What                                                                                                         | Where                                                                                                                                                                                                                                                                                                                                                                                                 |
| ------------------------------------------------------------------------------------------------------------ | ----------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| The schema: `CodegenRequest`, `CodegenResponse`, `GeneratedFile`, `Diagnostic`, `BackendOption`              | `crates/ridl-ir/proto/ridl/codegen/v1/plugin.proto`, with the deployment section's messages in `crates/ridl-ir/proto/ridl/codegen/v1/deployment.proto`, in the package `ridl.codegen.v1` beside `model.proto`, all compiled by the same `build.rs` and registered with the same `pbjson-build` builder                                                                                                |
| The trait `Backend`, the transitional `RawIr`, `ModelBackend`, `SCHEMA`, the encodings, `check_path`         | `crates/ridl-ir/src/codegen/contract.rs`, re-exported from `ridl_ir::codegen`                                                                                                                                                                                                                                                                                                                         |
| The five in-tree backends behind the trait                                                                   | `crates/ridl-backend-{rust,ts,proto,flatbuffers,podbuf}/src/contract.rs`. Rust is `pub struct Backend` over the request's model alone; the other four are `pub struct Backend<'a>` over `RawIr`, `generate` (TypeScript) or `generate_with` (proto3, FlatBuffers, podbuf)                                                                                                                             |
| The in-process host: one request per package and backend, every emit through the trait, the response written | `crates/ridlc/src/lib.rs` — `codegen_request`, `write_emits`, `write_response`, `run_build_with`                                                                                                                                                                                                                                                                                                      |
| The process host: `ridlc-gen-<language>`, `PATH` lookup, the pipe, the timeout, the error                    | `crates/ridlc/src/plugin.rs` — `PluginSpec`, `resolve`, `run`, `PluginError`                                                                                                                                                                                                                                                                                                                          |
| The flags                                                                                                    | `crates/ridlc/src/main.rs` and `crates/ridl/src/main.rs`, `--plugin`, `--plugin-timeout` and `--deployment` on `build`; documented in [`docs/book/cli-reference.md`](../book/cli-reference.md)                                                                                                                                                                                                        |
| The layout test plugin and its fixture                                                                       | `crates/ridlc/tests/layout.rs` and `crates/ridlc/tests/fixtures/cabin-layout.json`                                                                                                                                                                                                                                                                                                                    |
| The reference plugins                                                                                        | `crates/ridlc-gen-model/`, a binary over `ModelBackend`, and `crates/ridlc-gen-rust/`, a binary over the Rust backend; both `publish = false`                                                                                                                                                                                                                                                         |
| The parity tests                                                                                             | `crates/ridlc-gen-model/tests/parity.rs` and `crates/ridlc-gen-rust/tests/parity.rs`, each over every corpus package at the contract's level and every corpus entry at the command's level; the host's failure modes in `crates/ridlc/src/plugin.rs`'s tests; the flag's behaviour in `crates/ridlc/tests/cli.rs`; the messages' encodings and the path rule in `crates/ridl-ir/src/codegen/tests.rs` |

## 2. The contract

One request per package. In `ridl.codegen.v1`:

```text
CodegenRequest {
  string schema = 1;                  // "ridl.codegen.v1"
  string toolchain = 2;               // the ridlc version that wrote it, "0.2.0"
  Model model = 3;                    // the package's lowered model
  repeated BackendOption options = 4; // {key, value}, sorted by key, keys unique
  string artifact_base = 5;           // what ridlc names this package's files after
  optional Deployment deployment = 6; // one deployment of the system; absent when the build selects none (§7)
  string generated_marker = 7;        // the marker line, without a comment token; the host composes it
  string header = 8;                  // the project's header, normalised, without comment tokens; empty when none
}
CodegenResponse {
  repeated GeneratedFile files = 1;   // {path, oneof content {text | binary}}
  repeated Diagnostic diagnostics = 2;// {severity, message}
}
```

**`version` became `schema` and `toolchain`.** ADR-0020 decision 9 and the
driver write the request as `{version, model, options}`. The IR specification
§7, replaced the one field with two before the plugin design started, with its
reason: a bare number does not say which schema it counts, the package name
does, and a toolchain version is a different fact a consumer must not refuse on.
The request follows the specification. A consumer refuses a `schema` it does not
know with a diagnostic naming both values (the reference plugin does, §5) and
does not refuse on `toolchain`.

**The marker and the header are host facts, fields 7 and 8.** Amended 2026-10-06
(driftsys/ridl#746). `generated_marker` is
`@generated by ridl from package <pkg>. Do not edit.` with the dotted package
name, also in single-file mode, composed by
`ridl_ir::codegen::generated_marker`. `header` is the text of
`[codegen] header-file`, normalised by `ridl_ir::codegen::normalise_header`: a
`\r\n`, a `\n` and a lone `\r` are each one line break, so the text holds no
`\r`; no line keeps trailing whitespace; there is no leading or trailing blank
line. The loader first refuses (MANI-011) a file with a control character (C0,
DEL, C1, U+2028 or U+2029, other than a tab and a line break), found by
`ridl_ir::codegen::header_control_character`. Both fields are additive under the
IR specification §6, with no change to `SCHEMA`. The JSON writer emits both keys
in every request (pbjson `emit_fields` is on), so a project with no header sends
`"header": ""`. A backend writes the marker as line 1 of every file that can
hold a comment, the header lines next, then one blank line
(`ridl_ir::codegen::comment_preamble`); a backend for a format with no comments
ignores both. A plugin is recommended, not required, to write the marker; the
host does not check that it did.

**`artifact_base` is the one field the driver's shape does not name.** `ridlc`
names a package's artifacts after the package name in package and workspace mode
and after the input file's stem in single-file mode; that is a fact about the
build, not about the package, so the model cannot carry it, and every in-tree
backend needs it to name its one file. It is a typed field rather than an option
because it is the host's fact, not the backend's choice, and a plugin that lays
its output out another way is free to ignore it.

**A text file's content is a `string`.** The proto3 JSON mapping renders `bytes`
as base64, which would make every generated source file unreadable in the
response and in a fixture. Every file the in-tree backends emit is UTF-8 text,
so `GeneratedFile.content` is a `oneof` of `text` (a `string`) and `binary`
(`bytes`), and a backend picks the arm its file is. The IR stability note §5 had
flagged this for this stage; this is the decision.

**Options** are `{key, value}` pairs, not a `map<>`, because a `map<>` has no
canonical order (IR specification §3 item 3). The host builds one request per
package and backend, and each backend receives only the options of its own
`[backend.<name>]` table in the root manifest. The host sends the key
`encodings`, whose value is the table's encoding names joined by `,` in manifest
order, with no spaces. The keys `wasm`, `codec` and `transcode` also reach a
backend as options. A backend with no table, or with a table that sets none of
these keys, receives an empty list, except that the `rust` backend receives a
`wasm` option when the key `codec` of a table implies it. The host also reads
the boolean key `nested-members` of the table, which decides whether a plugin is
sent a nested interface member (see "Nested interface members" below), and does
not send it as an option. A plugin run from the command line receives the table
named after its `<language>`. What a backend does with a key it does not know,
or a value it cannot honour, is its own contract: every in-tree backend and the
reference plugin refuse it with an error diagnostic. The `wire-encoding` key is
retired and no host sends it.

**A diagnostic** is a severity and a message and nothing else: a backend has no
source span, because the model carries none. An unset severity is an error, so a
backend that forgets to set it has failed rather than warned.

**The encoding on the pipe** is canonical protobuf JSON, pretty-printed, through
the same generated impls as the IR and the model (`request_to_json`,
`request_from_json`, `response_to_json`, `response_from_json` in
`ridl_ir::codegen`). The request's `model` is the same JSON value as the
`--emit codegen-model` artifact, one indentation level deeper, so the two are
equal as JSON but not byte for byte; a plugin author's fixture is therefore a
file `ridlc` wrote, wrapped. `--emit codegen-request` writes the whole request
through the same renderer, to `<base>.codegen-request.json`, so the wrapper
itself is a file `ridlc` wrote too; it accepts options where the model emit
refuses them, because `options` is a field of what it writes
(driftsys/ridl#725). The reader keeps the IR's nesting ceiling of 1,000 JSON
levels; the deepest request the front end admits nests to 268 (the model's 267
plus one for the field), and a plugin's parser must provision that much. The
model's 267 is reached when the deepest shape is declared in another package and
the lowered package imports it, because `Model.foreign` wraps that declaration
in a `ForeignDeclaration`; the same shape declared in the lowered package itself
nests to 266. `request_from_json` ignores an unknown key at every nesting level
of the request, so a plugin built on `ridl-ir` keeps reading the requests of a
later `ridl` that adds a field. It still rejects an unknown enum name, because
that changes the meaning of a known field: a later `ridl` that adds an enum
value is a change an older plugin reports as an error, and that plugin must be
rebuilt against the `ridl-ir` that adds the value. A plugin built against a
`ridl-ir` release from before this rule must be rebuilt once. The response
reader stays strict: it rejects an unknown key, so a plugin that answers with a
field this schema does not have is reported as malformed rather than silently
accepted. A plugin that does not use `ridl-ir` reads the request leniently, per
the IR specification §8.

**Sizes and reservations.** The model states the maximum encoded size of every
payload, of every command and query request, and of every query reply, once per
wire encoding (`PayloadSizes`), as bounded, unbounded (FlatBuffers only) or
absent with a cause. It also sums them: `Interaction.reservation` is the memory
a call table reserves for one member, and `Interface.table_budget` is the memory
for the interface, each as a byte count or as `unsized` with the name of the
first payload or member that has no bounded size. A plugin that sizes storage
reads these two fields and does not add the payload sizes itself. Each
`Declaration` also carries `proto3` (field 24, added 2026-10-20 and additive
under [ADR-0029](../decisions/ADR-0029-stability-policy.md)): the proto3 size
state of the declaration's root message, absent on a constant. The Rust
backend's proto3 codec reads it as its `MAX_SIZE`, because the plugin path has
no IR to size from, and refuses a declaration whose state is not bounded
([the proto3 codec record](proto3-codec.md)). The sums and the states they read
are described in
[the catalog descriptor](catalog-descriptor.md#the-size-states). Each
`Interaction` also carries `limit` (field 24, additive): the payload limit in
bytes that a `[limits]` entry gives the member (its `[limits.interaction]`
entry, else the entry of its kind in `[limits.kind]`, else `default` clamped to
the default ceiling of its kind), copied from the IR's `Decl.limit`, and absent
when no entry applies, so that the member has the default ceiling of its kind.
The TypeScript backend writes it into the member table of `<base>.codec.ts`,
from which the TypeScript client reads each member's limit
([`ridl-transport-ws-ts.md`](ridl-transport-ws-ts.md)).

**Documentation fields.** Every doc carrier of the model (`Declaration`,
`Field`, `EnumValue`, `Arm`, `Interface`, `Interaction`, `Service` and `Param`)
carries `links`, `see`, `since` and `rules` beside its `doc`, and `Param`
carries a `doc` of its own
([ADR-0028](../decisions/ADR-0028-docs-in-generated-code.md) decision 5).
`DocLink.target` is a qualified name that a plugin maps with its own name
transform. Each `Rule` carries `text`, `ridl_ir::rules::render`'s line for it,
beside a `oneof kind` of structured fields. A new rule kind is a new `oneof`
member, which is additive, and a plugin renders `Rule.text` for a member it does
not know. What each field holds is in
[the book's chapter](../book/codegen-plugins.md#the-documentation-fields).

`Service.declared` (field 12) holds the spellings of the service's declared
name, for the inline form and the named form. The `Interface.identity` of an
inline shape stays the global name of the service, so a plugin reaches the
spellings of the declared name through `Interface.inline_of_service`, the index
of the `Service` in `Model.services`.

**The path rule** every host applies before it writes a file
(`ridl_ir::codegen::check_path`): `/`-separated components, none empty, none `.`
or `..`, no leading `/`, no drive letter, no backslash, no NUL. A response with
one path that breaks it writes nothing, and the refusal names the backend or the
plugin and the path.

### Nested interface members

The nested member of the model (`InteractionSlot.nested = 12` and the messages
`NestedSlot`, `NestedTarget`, `NestedTargetMember` and `NestedInstanceSlot`) was
added to the model by ADR-0038 decision 2. The request carries it unchanged:
`schema` stays `ridl.codegen.v1`, because the IR specification §6 counts a new
`oneof` member, and a message reached only through it, as additive, and §7
reserves a new package for a breaking change. A reader built before the member
sees the `oneof` unset, and a strict JSON reader would reject the unknown key,
so the host does not send the member unless the project says the plugin reads
it.

`NestedTargetMember` also carries `streams` (field 4, added 2026-12-25 and
additive under [ADR-0029](../decisions/ADR-0029-stability-policy.md)): the form
of the reply stream and of each stream parameter, present only for a member with
two or more streams. The request reader of `ridl-ir` ignores a key it does not
know.

The declaration is the boolean key `nested-members` of the plugin's
`[backend.<language>]` table in the root manifest, with the default `false`. A
plugin is an executable found on `PATH` and has no manifest of its own, so the
project's manifest is the only place the host reads. A non-boolean value is
MANI-015, and a member manifest that sets the table is MANI-016, as for every
key of the table. The book chapter
[Writing a codegen plugin](../book/codegen-plugins.md#nested-members) lists the
request field that gives each field of a catalog instance row.

The build entry point raises RIDL-167 before any plugin runs and before anything
is written; the [CLI reference](../book/cli-reference.md#ridl-build) states
when, and what the message names. `<language>` is the name in
`--plugin <language>[=<path>]`; the file name of the executable does not name
the table. The emit `codegen-request` accepts a nested member and writes the
nested slots. Every other in-tree emit accepts a nested member too, so the key
has no effect on an emit of the same name; one table name serves both, as
`[backend.rust]` serves `--emit rust` and `--plugin rust`. RIDL-168 belongs to
`--emit rust` and `--emit typescript` and is not raised for a plugin: a plugin
that cannot generate a part of a nested member answers with an error diagnostic
of its own.

The deployment section is unchanged. A `Region` lists the outer interface and no
instance, and a plugin finds the instance numbers of that interface in the
nested slot of the model.

The alternatives that were rejected:

- **A new protocol package (`ridl.codegen.v2`).** The IR specification §7
  reserves a new package for a breaking change, and this change breaks nothing
  for a reader that is not sent the fields. A new package would make every
  plugin move to a new schema for a feature most of them do not use.
- **Send the fields always, with no declaration.** A plugin that does not read
  `InteractionSlot.nested` would either reject the request (a strict JSON
  reader) or see a slot with no occupant and generate an interface without its
  nested member, with no diagnostic. The refusal is what stops that silent loss.
- **A declaration made by the plugin itself**, as a field of its response or as
  a probe run before the request. A response field arrives after the plugin has
  read the request, so an old strict plugin fails with a parse error and not
  with RIDL-167. A probe adds a second process run and a second document to the
  protocol, against the rule of one document in and one document out (ADR-0020
  decision 9).
- **A file that the plugin ships.** A plugin is an executable found on `PATH`,
  so a manifest of its own would be a new protocol artifact. The project's
  `[backend.<language>]` table is the one place the host already reads.
- **A field `NestedInstanceSlot.index`**, to mirror `nested_in.index` of the
  catalog row. The index is the position in `NestedSlot.instances` when
  `NestedSlot.count` is present, so the field would repeat a fact the request
  already states.

## 3. The in-process host

`ridlc::codegen_request(base, package, others, options, deployment)` builds the
request once per package — the model lowered once, over the same `others` every
code emit reads, so the request's model is the same JSON value as the artifact,
and the `deployment` section the build selected once, the same section in every
request — and `write_emits` hands each selected backend a copy of it whose
`options` are those of that backend's own `[backend.<name>]` table, through the
trait:

```rust
pub trait Backend {
    fn language(&self) -> &str;
    fn generate(&self, request: &v1::CodegenRequest) -> v1::CodegenResponse;
}
```

The signature is the contract's own, over the request alone. The Rust backend
reads the request's model, options and artifact base and never the raw IR, so it
is constructed with nothing. The TypeScript, proto3 and FlatBuffers backends are
still readers of the raw IR until their port, so each is constructed with a
`RawIr { package, others }` it keeps beside the request and reads in place of
`request.model`:

```rust
let raw = codegen::RawIr { package: ir, others };
let backend: Box<dyn codegen::Backend + '_> = match emit {
    Emit::Rust => Box::new(ridl_backend_rust::Backend),
    Emit::TypeScript => Box::new(ridl_backend_ts::Backend::new(raw)),
    Emit::Proto => Box::new(ridl_backend_proto::Backend::new(raw)),
    Emit::Flatbuffers => Box::new(ridl_backend_flatbuffers::Backend::new(raw)),
    Emit::CodegenModel => Box::new(codegen::ModelBackend),
    Emit::CodegenRequest => Box::new(codegen::RequestBackend),
    Emit::Catalog => /* the catalog descriptor, written directly, no request */,
    Emit::IrJson | Emit::IrText | Emit::IrBinary => /* a direct IR dump, no request */,
};
let response = backend.generate(request);
write_response(out_dir, Origin::InTree { language: backend.language() }, &response, diagnostics)?;
```

So what changes when a backend is ported is how it is built — `RawIr` leaves its
constructor, as it has left the Rust backend's — never how it is called, and the
request it is handed today is already the request a plugin is handed. The three
IR dumps and the catalog descriptor are not backends and take no request. The
request is built when a plugin runs or when an emit other than an IR dump is
selected, so a build whose only emit is `catalog` builds a request that nothing
reads.

`write_response` records the response's diagnostics — an in-tree backend's
message as it is, since the corpus snapshots pin those messages; a plugin's
prefixed with ``plugin `ridlc-gen-<language>`:`` — and then writes every file,
or none: none when the response carries an error, none when any path fails the
rule. A path with directories in it has them created. The `lib.rs` and
`Cargo.toml` a Rust emit writes are still gated on no error diagnostic being
present, which a plugin's error now also is. Both crate files begin with the
marker: a build of a standalone package names that package
(`@generated by ridl from package veh.cabin. Do not edit.`), and a workspace
build names none (`@generated by ridl. Do not edit.`), because its crate root
belongs to no one package. The header follows the marker, behind `//` in
`lib.rs` and `#` in `Cargo.toml`. A build overwrites either file only when it
begins with the comment token followed by `@generated by ridl`, or with the
marker an earlier release wrote (`// Generated by ridlc. Do not edit.`,
`# Generated by ridlc. Do not edit.`). `lib.rs` carries a `cfg_attr` that makes
the crate `no_std` with its `std` and `validate-pattern` features off, after the
preamble, and links `alloc` under the name `std` under the same condition
([Using the generated Rust code](../book/generated-code.md#cargo-features) says
why). It switches no lint off: each allow the emitter needs is on the generated
item that needs it, and `just demo` runs clippy with `-D warnings` on both
generated crates, as edition 2021 and as edition 2024. Single-file mode writes
no `lib.rs`.

## 4. The process host

`--plugin <LANGUAGE>[=<PATH>]`, repeatable, and `--plugin-timeout <SECONDS>`
(default 60), the same two flags on `ridl build` and `ridlc build`, spelled and
documented identically (ADR-0010's consistency rule). The precedent for the
value's shape is `protoc --plugin=[NAME=]PATH`: one flag, one naming convention,
one escape from it.

**Lookup.** `<LANGUAGE>` alone names `ridlc-gen-<LANGUAGE>`, found by walking
`PATH` in order and taking the first directory that holds a file of that name
(on Windows, `.exe` is also tried; no other extension). `<LANGUAGE>=<PATH>` runs
the executable at `<PATH>` and skips the lookup; the language still names the
plugin in every message. Every `--plugin` value is resolved before the build
compiles anything, and a value that resolves to nothing is an error diagnostic
that, like a compile error, suppresses every artifact — a misspelled plugin does
not leave every other artifact behind.

**The run** (`ridlc::plugin::run`): the executable is spawned with its standard
input and output piped and its standard error inherited, so a plugin's own
messages reach the terminal as `ridlc`'s do. The request is written on one
thread and the response read on another, so a plugin that writes before it has
read everything cannot block the host on a full pipe in either direction. The
host polls the child's exit every 10 ms until the timeout, then kills it. The
two pipe threads are not joined on the kill path: a plugin that started a child
of its own — a launcher script starting a JVM — leaves that child holding both
pipes after the plugin is killed, and a join would wait for the child rather
than for the plugin. That case was found by the timeout test, whose `sh` script
runs `sleep`.

**The errors**, each a `PluginError` whose message names the plugin and, where
one exists, the executable's path; `ridlc` reports each as an error diagnostic,
so the build exits 1, the same code an in-tree backend's failure exits with:

| Case                                                  | Message                                                                                                          |
| ----------------------------------------------------- | ---------------------------------------------------------------------------------------------------------------- |
| no `PATH` directory holds `ridlc-gen-<language>`      | ``plugin `ridlc-gen-kotlin` not found: no directory on PATH holds an executable of that name; install it, or …`` |
| the executable cannot be started                      | ``plugin `ridlc-gen-kotlin` (<path>) cannot be started: <os error>``                                             |
| a non-zero exit, or a signal                          | ``plugin `ridlc-gen-kotlin` (<path>) failed: exit status: 3``                                                    |
| still running at the timeout                          | ``plugin `ridlc-gen-kotlin` (<path>) did not finish within 60 s and was killed; raise `--plugin-timeout` …``     |
| exit 0 but standard output is not a `CodegenResponse` | ``plugin `ridlc-gen-kotlin` (<path>) returned a malformed response: not a `ridl.codegen.v1.CodegenResponse`: …`` |
| a response file path that breaks the rule             | ``plugin `ridlc-gen-kotlin` returned a file path `../x` that ridlc will not write: the path has a `..` …``       |

A response that carries an error-severity diagnostic is not a host failure: it
is a backend that failed, reported through `write_response` like an in-tree
one's.

**Exit codes.** A plugin problem is exit 1, not 2, on both binaries: ADR-0010
decision 1 gives 2 to a run the tool could not complete for a reason outside the
input — an unreadable file, a usage error — and 1 to a run that completed and
found an error. The build completes; the plugin's failure is one of its
findings, beside a compile error, and an in-tree backend's refusal already
exits 1. A `--plugin` value that does not parse (`=/x`, `a/b`) is a usage error
and exits 2 before anything is compiled.

## 5. The reference plugins

`crates/ridlc-gen-model/` builds `ridlc-gen-model`: `--emit codegen-model` as a
process. It reads one `CodegenRequest` from its standard input, refuses a
`schema` other than `ridl.codegen.v1` with a diagnostic naming both values,
generates through the same `ModelBackend` the in-process host calls — one file,
`<artifact_base>.codegen.json`, the model written back through `to_json_pretty`
— and writes the response to its standard output. Input that is not a request is
a message on standard error and exit 1, which the host reports. It opens no
file. It depends on `ridl-ir` alone.

`crates/ridlc-gen-rust/` builds `ridlc-gen-rust`, the same shape over the Rust
backend: `--emit rust` as a process. It reads one `CodegenRequest`, refuses an
unknown `schema` the same way, generates through the same
`ridl_backend_rust::Backend` the in-process host calls — one file,
`<artifact_base>.rs`, from `generate_pipeline` over the request's model — and
writes the response to its standard output. It opens no file. It depends on
`ridl-ir` and `ridl-backend-rust`. It exists because the Rust backend reads the
model: before that the backend read the raw IR, and a plugin has none.

Both read nested members. The `nested-face` corpus entry sets
`nested-members = true` in `[backend.model]` and `[backend.rust]`, and each
parity test compares that entry like every other; a copy of it without the key
is refused with RIDL-167 and writes nothing. `ridlc-gen-rust` generates the face
of a nested member through the same `Backend` as `--emit rust`. A nested target
with a stream member or an upload is generated like any other. For a target of
another package the plugin refuses, with its own text, which cites
driftsys/ridl#1545. A plugin receives the model of one package, so it cannot
tell whether the Rust emitter generates a face for an interface of another
package. `ridlc-gen-rust` therefore answers an error diagnostic and no file for
every nested member whose interface another package declares, one diagnostic per
member, before it calls the backend (driftsys/ridl#1545). The refusal covers
members that would compile, which is the accepted cost for a test-only plugin.
`--emit rust` has the IR of every package in scope and refuses, with RIDL-168, a
nested member whose interface the emitter skips.

Both are test-only: `publish = false`, not installed by any release, never on a
user's `PATH`. The test suite reaches each as `CARGO_BIN_EXE_<name>`, which
cargo sets for the crate's own integration tests and which is why each parity
test lives in its own crate rather than in `ridlc`: no installation, no `PATH`,
no network, under `just test` as it is. Each adds its own scope to
`.git-std.toml`.

## 6. The parity test, and what it proves

ADR-0020 decision 11, as amended 2026-09-22, makes the parity test the in-tree
Rust backend run as a plugin; that test exists in
`crates/ridlc-gen-rust/tests/parity.rs`, on the two levels below with
`ridl_backend_rust::Backend` and `ridlc-gen-rust` in place of `ModelBackend` and
`ridlc-gen-model`, and `--emit rust` in place of `--emit codegen-model`. Its
command's level compares the per-package `.rs` sources: `lib.rs` and
`Cargo.toml` are what `ridlc` writes for itself, no backend produces them, and a
build that names only a plugin writes neither.

It could not be written before the port. The Rust backend read the raw IR, a
plugin has none, so no test could make it byte-identical through the host. The
two ways to run it anyway — carry the raw IR in the request during the
transition, or reconstruct the IR from the model in the plugin — were rejected:
the first violates the rule that the request carries the model and, under the
compatibility rule, leaves a field in `ridl.codegen.v1` that can never be
removed; the second is a second lowering in reverse, thrown away once the
backend was ported.

The `ridlc-gen-model` test stays beside it, and is the one described below: it
is the narrower proof, over the one backend whose output is a function of the
request alone, and it is what a change to the host itself fails first. It runs
on two levels, in `crates/ridlc-gen-model/tests/parity.rs`:

- **At the contract's level.** For every package of every corpus entry, with the
  scope the CLI gives the backends (every sibling plus `ridl.std`), one
  `codegen_request` is answered by `ModelBackend` in process and by
  `ridlc-gen-model` through `ridlc::plugin::run`, and the two responses are
  equal — every file, every byte.
- **At the command's level.** Every corpus entry is built twice through
  `run_build_with`, once with `--emit codegen-model` and once with
  `--plugin model=<the built binary>` and no emit, and the two output
  directories hold the same files with the same bytes. An entry that does not
  build writes nothing either way, and the test asserts the two builds agree on
  that too.

What the `ridlc-gen-model` test proves: the host, end to end — the request
rendered and parsed, the response parsed and written, the file under `--out-dir`
with the same name and bytes, the process started and reaped — and that the
model survives a parse and a re-render byte for byte, which is the canonical
form's own conformance obligation. What it does not prove: that the model is
sufficient for a language backend. That is what the `ridlc-gen-rust` test
proves, over a backend whose output is a whole Rust crate's source, and what the
unmoved snapshots of `crates/ridl-backend-rust/src/snapshots/`,
`crates/ridlc/tests/snapshots/` and
`crates/ridl-backend-rust/tests/generated/interaction_face.rs` prove beside it:
the model carries every fact that output is a function of.

**The snapshots and `ridl build` generate over different scopes.** The Rust
snapshots of `crates/ridl-backend-rust/src/snapshots/` and the Rust snapshots of
the corpus harness (`crates/ridlc/tests/corpus.rs`) are taken with an empty
scope: the backend lowers with `others` equal to `&[]`, so a type that reaches
another package gets no codec, and a snapshot that includes the codec carries a
`__RIDL_FB_NO_CODEC_*` note for it. `ridl build` lowers each package over
`ridlc::catalog_scope` (every package of the workspace, plus `ridl.std` when a
package references it), so the same type gets its codec there. The corpus
harness uses `catalog_scope` for its codegen model snapshot
(`corpus__codegen@*`), and `generate_rust_beside` gives the composed compile
proofs the other packages of the entry. A change to what the Rust backend emits
for a cross-package reference is therefore visible in those proofs and in a
build, and not in the Rust snapshots.

**The other four backends stay on the raw IR** — TypeScript, proto3, FlatBuffers
and podbuf — until their own stories port them, and are not plugins until then.
TypeScript, proto3 and FlatBuffers each keep the fact-level drift test of the
model design note §8.1
(`crates/ridl-backend-{ts,proto,flatbuffers}/tests/model_drift.rs`), which is
what catches the model and a backend deriving one fact differently. The Rust
backend's is deleted: every fact it compared is a function of the model by
construction now, so the test could not fail.

## 7. The deployment section

`CodegenRequest` has an optional field `deployment` (number 6) of the message
`Deployment`, declared in
`crates/ridl-ir/proto/ridl/codegen/v1/deployment.proto` and imported by
`plugin.proto`. It holds the facts of one concrete deployment of a system that a
plugin needs to lay out memory for it. The emitter is
`crates/ridl-ir/src/codegen/deployment.rs`, `lower_deployment`: an emitter over
the lowered system artifact of the IR, as
[ADR-0022](../decisions/ADR-0022-rsdl-system-in-the-ir.md) decision 1 requires,
and not a second lowering. `ridlc::select_deployment` in
`crates/ridlc/src/lib.rs` chooses the deployment.

The section is a field of the request beside the model and never a part of
`Model`, so a model stays a function of its package and its scope, and
`--emit codegen-model` is unchanged. Every request of one build carries the same
section, whichever package the request is for. A plugin generating package P
finds P's regions and P's messages in the section, and the payload sizes of P's
messages in P's model: the section carries no payload size.

**A plugin finds its region by the unit name.** A region is the catalog of one
unit ([ADR-0022](../decisions/ADR-0022-rsdl-system-in-the-ir.md) decision 6),
and P can be one of several source packages of that unit. P's model carries
`Catalog.package`, which holds the unit name and keeps its field name and number
for that reason (renaming it to `name` was rejected: it breaks the generated
accessors of every plugin and changes nothing on the wire), so a plugin looks
its region up by `Catalog.package` and not by `Model.name`. The interface names
of a region are catalog names, relative to the unit (`cluster.SpeedDisplay`),
while `Model.interfaces[i].name` stays the short name. `Catalog.hash` is the
hash of the unit's catalog, `Catalog.retired` lists the unit's retired entries
as the lock spells them, and `Catalog.compatible` lists the hashes of the
earlier catalogs of the unit that the toolchain kept under the history rules of
[ADR-0014](../decisions/ADR-0014-ir-encodings.md) decision 15, or carried over
unchanged because this catalog's hash is the newest published one (newest first,
empty when no baseline applies; see
[the catalog descriptor](catalog-descriptor.md#the-catalog-hash)), each for
every request of every source package of the unit.

**A request with no deployment is unchanged.** The field is absent, and the
request is byte for byte the request written before the field existed. The field
is additive under the compatibility rule of
[the IR specification](../specification/ir-specification.md) §6. The generated
request reader of `ridl-ir` ignores an unknown key, as §2 says, so a plugin
built on it and a plugin outside this workspace both ignore a field they do not
know.

### What the section carries

In this order:

1. **Identity.** The system's qualified name and the deployment's bare name.
2. **Regions**, in catalog name order. Each has the catalog name, the 32-byte
   catalog hash, and the interfaces of the region in interface number order,
   each with its name, number, `inline` and `provisional` flags and the closure
   service that lists it.
3. **Instances**, in the placement order of the system IR. Each has the
   component, the instance name, the machine and the `external` flag, the
   interfaces the instance offers (the regions whose slots it writes), the
   interfaces it requires (one key per interface, in the order of `offers`), the
   catalogs it maps (the catalogs its `requires` lines reach), the backend keys
   of the placement line that placed the instance, as declared, and the
   instance's `number` from `instances.lock` with its `provisional` flag, true
   when the lock holds no entry for the instance yet. An instance that offers,
   requires, maps or declares nothing is listed with empty lists.
4. **Channels**, in the order (catalog, interface number, member ordinal,
   producer component, producer instance). A channel is one member of an
   interface from one producer instance, with that member's kind, the producer
   endpoint, and the consumer links in (component, instance) order. A consumer
   link carries its crossing, its encoding and the sizing values of the
   channel's kind. An event channel also carries its ring depth.
5. **Bindings**, in binding name order.

The section states no count that is the length of a list.

**The order rule.** Every repeated field is in the order stated above, so two
builds of one workspace write the same bytes. Reordering the placements in the
source does not change the channels' order, because the order does not come from
the placements. The lowering of the system writes the routes in (catalog,
interface number, member ordinal) order, and the emitter sorts the producers of
each route by (component, instance) and the consumer links of each channel by
(component, instance).

**One channel per producer instance.** A redundant provider set, one route whose
producers are two instances of one component, gives two channels per member,
each with its own consumer links. The links are not merged into one channel. A
producer instance that no link names has a channel with no consumer link.

### The encoding rule

The encoding of a consumer link derives from its crossing and from nothing else,
by the matrix of
[ADR-0020](../decisions/ADR-0020-third-encoding-runtime-layering-and-plugin-system.md)
decision 2:

| Crossing            | Encoding    |
| ------------------- | ----------- |
| `same machine`      | FlatBuffers |
| `different machine` | proto3      |
| `off-board`         | proto3      |

A crossing that is unspecified or unknown gives the unspecified encoding. No
link carries the `podbuf` encoding: the enum value exists in the schema, and no
rsdl fact selects it. The choice between a shared-memory store and a local
socket on one machine stays the plugin's. Both carry FlatBuffers, so the choice
does not change a size.

This rule is also what RSDL-807 (`link-encoding-not-emitted`) compares a
`[backend.<name>] encodings` list against, once per emitted backend that can
carry a codec — the Rust emit and each plugin, not a schema emit, whose backend
takes no `encodings` option; it is aligned with the transport defaults when
`podbuf` or a shared-memory transport lands.

A backend named by both an `--emit` and a `--plugin` is compared once, so its
links draw one diagnostic rather than one per name. A plugin that emits a schema
only, as `ridlc-gen-model` does, declares that with an empty list:

```toml
[backend.model]
encodings = []
```

A `[backend.<name>]` table whose `encodings` list is empty says that the backend
emits no codec, and RSDL-807 does not compare it. A table written with no
`encodings` key at all is the same declaration: the manifest records the two
forms alike, both meaning types only (`BackendTable::encodings`). A backend with
no table at all is compared, and every link of the selected deployment that
carries an encoding warns, so a build that never declared its encodings is still
reported. The empty list is the per-backend way to silence the warning; the
`[lints]` level is global and silences it for every backend at once
(driftsys/ridl#853).

### The depth rule

A `Depth` is an optional value and the source of that value. Three sources are
written.

- **Derived.** An event's depth is the contract bound, `ceil(max / min)` over
  the event's resolved timing
  ([ADR-0015](../decisions/ADR-0015-qos-absorption-and-rpc-bounds.md) decision
  21). The resolved timing includes the default timing of
  [the ridl language reference](../specification/ridl-language-reference.md)
  §9.1, so an event written with no timing has both bounds. The quotient is
  computed on the exact-decimal microsecond strings of `Timing` as integers,
  never in floating point.
- **Underivable.** The value is absent when the timing has an explicit half-open
  range, so one bound is missing, and when an event carries no timing at all. It
  is also absent when the lower bound is zero, so there is no quotient; when an
  operand is not `digits[.digits]`, or is too large to scale; when the quotient
  is zero, because a depth is at least 1; and when the quotient does not fit in
  32 bits. The emitter records every one of these the way it records a missing
  bound.
- **Declared.** The value is the `depth` that an rsdl key states, resolved for
  the link by the precedence of
  [the rsdl language reference](../specification/rsdl-language-reference.md) §5:
  the placement line of the consuming instance, then the deployment. A declared
  value replaces the derived one, whether it is above or below the contract
  bound.

Every consumer link of an event channel carries the declared depth when one
resolves for it, and the member's derived depth otherwise. The channel's ring
depth is the maximum over its consumer links, with the source of the link that
supplies it: on an equal value, the declared link supplies the source. It is
absent when any link's depth is absent. An event channel with no consumer link
takes the member's contract bound as its ring depth.

The resolution is per key, so a placement line that writes `slots` alone still
takes the deployment's `depth` and `budget`.

A **command or query channel** carries on each consumer link the declared
`slots` with the declared source, or sixteen slots with the default source when
none is declared. It carries the declared `budget` with the declared source, or
no budget when none is declared, in which case the budget is absent and its
source is unspecified. A **signal or fixed channel** carries no sizing fields.

### The selection

`ridl build` and `ridlc build` take `--deployment NAME`
([CLI reference](../book/cli-reference.md)). The flag names a deployment of the
workspace's system; a workspace has at most one system.

- A workspace whose source declares exactly one deployment needs no flag: the
  request carries it, unless an `RSDL-7xx` error removed that one deployment
  from the system IR, in which case nothing is carried and the build reports
  that error and exits 1.
- A workspace whose source declares several deployments and no flag carries
  none. The count is the count the source declares, so a deployment an
  `RSDL-7xx` error removed from the system IR still counts: a workspace that
  declares two carries neither.
- A workspace with no system and no flag carries none.
- A `NAME` that the system does not declare exits 2 and names the deployments it
  does declare, unless the build has already drawn an error of its own: that
  error takes precedence, so the build reports it and exits 1.
- A workspace with no system, and a workspace whose system declares no
  `deployment` block, built with `--deployment` are the same bad flag value.
  There is no deployment to name in either, so the message states which of the
  two it is rather than listing nothing.
- A deployment that an `RSDL-7xx` error removed from the system is not unknown:
  the build reports that error and exits 1.

### Bindings, and what is not built

The `bindings` list holds the `websocket` row (binding version 3, data-plane
frame header at most 20 bytes, envelope 16 bytes), from
[the frame specification](../specification/frame-specification.md) §11.1. The
emitter writes one entry per row of the table of known bindings
(`crates/ridl-ir/src/codegen/bindings.rs`), in name order.
`ridl_ir::codegen::known_bindings()` returns the same rows, and the binding
sizes test of `ridl-transport-ws` (`crates/ridl-transport-ws/tests/sizes.rs`)
checks the `websocket` row's sum against frames that crate writes
([its design record](ridl-transport-ws.md)).

The overhead of a binding is not part of any payload size. A plugin that sizes a
socket message adds the frame header and the envelope of the binding the message
crosses to the payload bound, so a socket message size is unavailable for a
binding the table does not list.

Nothing in the shipped toolchain reads the section: the Rust backend and the two
reference plugins ignore it, and no `--emit` value writes the request out. The
request is built in memory, and what a build hands a plugin is checked by
running a plugin that saves each request it is given
(`crates/ridlc/tests/cli.rs`).

### The layout test plugin

`crates/ridlc/tests/layout.rs` holds `LayoutBackend`, a test plugin that
implements `ridl_ir::codegen::Backend` and reads the request alone: no raw IR
and no file. It computes, for the deployment of `examples/cabin`, the byte
layout of each region and the maximum size of each message that crosses a
socket, and its output is compared with
`crates/ridlc/tests/fixtures/cabin-layout.json`, a fixture in which a comment
beside each number states how the number follows from the request. The test
shows that the request carries every input those two layouts need. The layout
rule belongs to the test plugin: it is stated in the plugin's module comment,
and neither the toolchain nor the request prescribes it.

The fixture states the socket message sizes the `websocket` row gives: 20 + 16 +
8 = 44 bytes for `Cabin.warning`, whose proto3 bound is 8, and 20 + 16 + 6 = 42
bytes for each of the other three members, whose payloads are named scalars
sized as their root box messages. A member with no proto3 bound would be `null`;
no member of `examples/cabin` has one. A second test checks the same sum on its
own. Declared sizing values are not in the `examples/cabin` source; another test
in the same file builds a workspace in a temporary directory that declares
`depth`, `slots` and `budget` and checks that each declared value reaches the
request with the declared source.

### The podbuf projection

`Model.podbuf` (`PodbufProjection`) carries the layout that
`ridl_ir::projection::podbuf` computes, so that a plugin never computes the
layout law again (ADR-0020 decisions 8 and 9). It holds one flat list, `heads`,
and every reference from one head to another is an index into that list. A
second list, `boxes`, holds the one-field head of each named scalar, enum and
enum set that can be laid out, with the declaration index: such a type is a
payload root by itself, with its value at offset 0 of its box. A box is in no
index of `heads`. `Declaration.podbuf` is the size state of a declaration as a
payload root, and the bound a generated `Payload<Podbuf>` carries.

The codegen model preserves the optional marker on an array element, but podbuf
has no presence bit for that element. A plugin that emits podbuf must refuse
optional array elements in the heads it emits and can use
`ridl_ir::codegen::podbuf_optional_element_error` to check each head.

- **Order.** The heads of the declarations come first, in `Model.declarations`
  order: a struct and a union each have one head, any other declaration has
  none. The heads of the named induced tuples follow, in `Model.tuples` order.
  The heads reached from those come last, in the order a depth-first walk of the
  fields reaches them: the entry head of a map, the head of each arm of a union,
  and a struct or union of another package that a field lays out inline.
- **Source.** `PodbufHead.source` is the declaration index, the tuple index, a
  `MapEntry` whose `path` is the declaration name followed by the names of the
  fields that lead to the map, an `ArmHead` that names the union declaration and
  the arm ordinal (and, for a union of another package, the index into
  `Model.foreign`), an index into `Model.foreign`, or a `NestedTuple`, a tuple
  written inside a struct of another package, with the `package` that declares
  it and the induced `wire` name that package gives it. `wire` is always the
  name the declaring package's own lowering gives the tuple, whatever order the
  importing package reaches that package's declarations in.
- **Size and alignment.** `size` is a multiple of 8 and `align` is 8 for every
  head. A head with no field has size 0.
- **Fields.** Each `PodbufField` has the `offset`, `size` and `align` the law
  gave, a `source` (a struct field with its name and ordinal, a flags field, a
  union tag, a union head's arm descriptor or the one value of a scalar arm, a
  tuple position with the typl name of the tuple field in `position_name`, a map
  key or a map value), the `form`, and, for an optional field, the `optional`
  flag bit. The name travels with the position so that a backend spells the
  member of a tuple head the same way in the package that declares the tuple and
  in a package that lays it out inline. `pads` lists the unused byte runs.
- **Forms.** A struct, a tuple or a union written as a field is laid out inline
  as a copy of its own head. The form names the head of the type it was written
  with (`inline_head`): the head of that declaration, the foreign head for a
  type of another package, or for a tuple written at the field that tuple's own
  head: the head of its entry in `Model.tuples`, or the one `NestedTuple` head
  of a tuple of another package, keyed by its package and wire name. Two
  declarations with one layout have two heads; when two tuple positions share
  one entry and one head is stated in
  [ADR-0031 decision 7](../decisions/ADR-0031-podbuf-projection-rules.md). A
  descriptor form says what the tail holds: a bounded string or bytes (`min`,
  `max`), an array (the element form, the stride `elem_size`, `min`, `max`), a
  map (the entry head, `elem_size`, `min`, `max`) or the arms of a union (the
  ordinal and head of each arm).
- **Refused heads.** `Model.podbuf` is set whenever the toolchain lowers a
  package. A struct, a union or a tuple that cannot be laid out has no head; it
  is listed in `refused` with its source and a cause. A valid workspace reaches
  that only when a head is larger than a `u32` offset can address (an inline
  array of such a head included); the other causes are malformed IR: a string or
  bytes with no bound, a stream field, a name that does not resolve, or a type
  that reaches itself. A head that needs a refused head is refused too, and its
  cause names that head. Every other head is emitted. The podbuf checks report
  the too-large head (RIDL-153) when `podbuf` is a selected encoding.
- **Sizes.** `PayloadSizes.podbuf` and `Reservation.podbuf` are filled by the
  same sizer as the other two encodings. A request of several parameters is
  sized as an induced struct under proto3, FlatBuffers and podbuf alike. A
  stream parameter is not a parameter of the request: the induced struct holds
  the non-stream parameters only, so `put(info: DocInfo, data: <bytes>)` has the
  request `DocInfo`, and the stream is in `Interaction.streams`. That list holds
  one `StreamShape` per stream in ascending `no` (0 for the reply stream, `k`
  from 1 for the `k`-th stream parameter), empty for a member with no stream. A
  member whose `Interaction.streams` is not empty has a request of its
  non-stream parameters only, and a plugin must not emit it as a plain call; a
  model written before `Interaction.streams` existed had neither `request` nor
  `request_tuple` for a member with a stream parameter (a query whose reply
  alone is a stream had its `request`), so a plugin that does not read the list
  skips every member whose list is not empty. A streamed reply adds nothing to
  `Interaction.reservation`: its chunks are not held by the call table, and the
  member's limit bounds each one (ADR-0032 decision 14), so the model's
  reservation and the Rust backend's `RESERVATIONS` row agree.

### The proto3 projection

`Model.proto3` (field 12, `Proto3Projection`) carries the proto3 message layout
and the refusals computed by `crates/ridl-ir/src/codegen/proto3.rs`. It is set
for every package the toolchain lowers, whatever `encodings` the manifest
selects. A plugin reads these facts rather than deriving proto3 rules. The
schema is `crates/ridl-ir/proto/ridl/codegen/v1/model.proto`, under "The proto3
projection".

- **Order.** `messages` lists one message per representable struct, union, named
  scalar, enum and enum set in `Model.declarations` order, then one per
  representable named tuple in `Model.tuples` order. A constant has neither a
  message nor a refusal. Every tuple with a name in this package is considered,
  including one that no payload carries; the Rust codec lays out only the tuples
  it reaches. A tuple lifted from a declaration of another package has no name
  in this package and has neither a message nor a refusal here; the declaring
  package's own projection lists it.
- **Name and source.** `Proto3Message.name` is the message name without its
  package: the declared name of a struct or union, `<Name>Box` for a named
  scalar, enum or enum set, and the tuple's wire name (its Rust name if the wire
  name is empty). `source` selects `struct_declaration`, `union_declaration` or
  `root_box`, each an index into `Model.declarations`, or `tuple`, an index into
  `Model.tuples`. A union's fields are the arms of `oneof value`.
- **Fields.** `fields` is in field-number order. The numbers need not be dense:
  reserved and retired slots have no field. A struct field and a union arm take
  their ordinal; a tuple field takes its position plus 1; a root box has one
  field, `value = 1`. `Proto3Field.source` identifies the struct field or union
  arm by its source name, the tuple field by its zero-based position, or the box
  value with `box_value`.
- **Wires.** `Proto3Wire.kind` selects `scalar`, `text`, `bytes`, `enumeration`,
  `message`, `array` or `map`. A scalar carries its proto3 type and wire type;
  numeric and boolean values and an enum set's integer use that arm.
  `Proto3WireType` enum values are not protobuf wire-type numbers: VARINT maps
  to 0, I64 to 1, LEN to 2 and I32 to 5. Text and bytes use the length-delimited
  wire type. An enum carries a `TypeRef` and is an int32 varint. A message
  reference indexes `Proto3Projection.messages` for a local struct, union or
  tuple, or `Model.foreign` for a struct or union of another package. An array
  carries its element wire, with `packed` true exactly when that wire is
  `scalar` or `enumeration`; text, bytes and messages are not packed. A map
  carries its key and value wires. Its entry message is not listed in
  `messages`: key is field 1 and value is field 2.
- **Defaults.** `Proto3Wire.default_is_legal` (field 1) states whether the
  proto3 default is a legal value of the type. Every wire carries it, including
  a root box's value, an array's element, and a map's key and value. For a
  numeric scalar or boolean, it is true when 0 is within the constraint's range
  and on its step grid, or when there is no constraint. A named scalar uses its
  own constraint. For text and bytes, it is true when that constraint's length
  lower bound is absent or 0. For an enum, it is true when its zero member
  indexes a declared value or the enum is open. For an enum set or a message, it
  is always true. For an array or a map, it is true when the count lower bound
  is 0; an element, key or value follows its own type's rule. When the flag is
  true, an absent field with implicit presence, map key or map value is taken as
  the proto3 default and then verified as a present value would be; when false,
  an absent value is malformed. An empty string is still checked against its
  pattern, and an absent message is verified as the empty message, which can
  fail on a field of its own or on a union with no arm. A writer omits a value
  at its default only when the flag is true. This field has existed since
  `Model.proto3`, so every writer that writes a `Proto3Wire` sets it, and
  `false` always means the default is not legal.
- **Name collisions.** A package whose proto3 names collide has no valid
  `.proto`, and neither `messages` nor `refused` records it. The in-tree Rust
  and proto backends read the rule from
  `ridl_ir::codegen::proto3_names::refusal`
  ([the proto3 codec record](proto3-codec.md)).
- **Refusals.** A refused declaration or named tuple has no message; a tuple
  with no name in this package has neither a message nor a refusal here, because
  it comes from another package's declaration, whose projection lists it.
  `refused` lists its source index and a `Proto3RefusalCause`, in declaration
  order and then tuple order. The causes are `OPTIONAL_COLLECTION` (an optional
  array or map field), `OPTIONAL_ELEMENT` (an optional array element, map key or
  map value), `NESTED_COLLECTION` (an array of arrays or maps, or a map value
  that is an array or map), `MAP_KEY` (a key refused by the projection's rule,
  which admits integral, boolean, string, enum and enum-set keys), `ENUM_VALUE`
  (a live or retired enum value outside int32), `FIELD_NUMBER` (0, 19000..=19999
  or above 536870911), `REFUSED_DEPENDENCY`, and `OTHER` (an input the walk
  cannot represent, such as a missing type, an unresolved reference, an empty
  union or an empty strict enum). `member`, when present, names the member as
  `Owner.field`; an enum's own refusal names its value when that value has a
  name. For a member using an enum with values outside int32, it names the using
  member, including when the enum is foreign. The walk records each refused
  member and each enum value outside int32; several such values can give several
  entries for one member. Within a source it preserves the refusal walk's order,
  and the Rust backend reports the first direct refusal whose source it emits.
  For every cause except `REFUSED_DEPENDENCY`, `message` is the diagnostic text
  the Rust backend reports for that refusal, unchanged. A message that needs a
  refused local message is refused transitively with `REFUSED_DEPENDENCY`, no
  `member`, and the text
  `` `<name>` needs the refused message `<other>`: <the message of other> ``.
- **Sizes.** The projection and the size states are independent. A representable
  declaration without a finite bound is in `messages`; its `Declaration.proto3`
  size state still records why it has no bound. Having a message therefore does
  not imply that the Rust backend can emit a codec for it: that backend also
  requires a bounded size state.

The Rust codec reads this projection. Its derivations specific to Rust and the
agreement checks with the schema emitter are described in
[the proto3 codec record](proto3-codec.md#the-wire-mapping).

## 8. What a plugin author reads

The book chapter [Writing a codegen plugin](../book/codegen-plugins.md) is the
guide for a plugin author, and its "Reading order" section is the reading list.

## 9. Where the records and the code disagree

1. **ADR-0020 decision 11's text before its amendment, the
   [release-scope note](../archive/2026-09-12-release-scope-and-plugin-system-design.md)
   §3.8's "Proof without a second language", and issue #322's `Done when` all
   named `ridlc-gen-ts`.** Decision 11 is amended in place; the note is a
   reasoning trail and is not edited; #322 is corrected by comment. The roadmap
   row said "both in-tree backends ported onto it" and is corrected to the Rust
   backend alone, the other three following in their own stories.
2. **ADR-0020 decision 9 and the driver write the request as
   `{version, model, options}`.** The IR specification §7 fixed `schema` and
   `toolchain` instead (§2 above), and `artifact_base` is added. Decision 9 is
   not edited: it summarizes, and the specification is the record it defers to
   for the request's fields.
3. **The sequencing plan names the reference plugin as "a binary that wraps the
   in-process Rust backend".** §6 above: not possible before the Rust backend
   read the model without violating the model-only rule, so the first reference
   plugin wraps `ModelBackend`, and `ridlc-gen-rust` was added beside it.
4. **The design note §8.3 says "no second entry point over the model is added:
   `generate_with` keeps its signature".** True; the trait is a second face over
   the same entry points, not a second entry point, and `generate_with` is
   unchanged.
5. **Tuple names differ between the Rust backend and the wire backends.** The
   Rust backend spells an induced tuple with `camel_case` and nests it by field
   name; the proto3 and FlatBuffers backends nest by `Field<N>` and spell a
   service's global name with their own `type_name`. The model carries
   `DottedName.joined_camel` and both induced-name rules, so each backend reads
   its own. **Decided: not pinned.** The names are internal to each backend's
   output and cross no wire boundary, and pinning one rule would be an
   [ADR-0016](../decisions/ADR-0016-schema-projection-and-the-name-transform.md)
   amendment and a breaking change to one side's generated names, for symmetry
   only (driftsys/ridl#1381).
6. **The Rust and TypeScript printers emit less across packages than the model
   resolves.** The Rust derives (a struct that uses a foreign type derives no
   `Copy`, `Eq` or `Hash`) are conservative, and so are the TypeScript defaults
   and inits (a foreign field default, or a union with a foreign first arm,
   gives no `init`): correct, and lifting them changes what the generated code
   contains (**Open:** driftsys/ridl#1382). The Rust backend decides a `Default`
   impl from the declaration a reference names, so a type of another package of
   the build counts as a type of the same package does (driftsys/ridl#1617),
   with one exception: a tuple that an interaction induces gets no `Default`
   when a field has a type of another package itself, or holds one in an array,
   a map or a nested tuple. The Rust backend emits a constant typed by a named
   scalar of another package when the caller hands it the package that declares
   the scalar: an integer, float or boolean constant as a value of that scalar's
   type, through its constructor, a string-backed constant as a `&str` literal,
   and a bytes-backed constant not at all. The TypeScript backend emits such a
   constant under the same condition: an integer or float constant as a
   `number`, a 64-bit integer constant as a `bigint`, a boolean constant as a
   `boolean`, a string-backed constant as a string literal, and a bytes-backed
   constant not at all. A contract clause on a parameter or a reply of a foreign
   scalar type is translated by the Rust backend, and the interface keeps its
   face, when the caller hands the backend the package that declares the scalar
   (`generate_pipeline` with `others`, as `ridl build` does); otherwise the
   clause is refused with a note that names that cause (driftsys/ridl#1414).
7. **The model's unbounded-member facts are computed over the scope the codec is
   handed.** Resolved: a cross-package aggregate that exceeds the FlatBuffers
   ceiling is an error, as the same shape in one package is, and the attribution
   can name a member from another package. A build that passed with the codec
   withheld and a note now fails (driftsys/ridl#1383).
8. **The corpus harness and the CLI generate over different scopes.** Resolved:
   [section 6](#6-the-parity-test-and-what-it-proves) states the difference.
9. **The module documentation of the TypeScript backend's `generate` names an
   `interact` module that does not exist**
   (`crates/ridl-backend-ts/src/lib.rs`). The interaction layer the language
   backends shipped was retracted by ADR-0018. A stale intra-doc link.
   **Resolved:** the documentation of `generate` now says that an interface and
   its interactions emit nothing (driftsys/ridl#1385).
