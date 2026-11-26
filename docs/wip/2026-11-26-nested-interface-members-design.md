# Nested interface members: the language surface (E2.14)

Status: design for driftsys/ridl#1084, written 2026-11-26 for release 0.24.0. It
narrows and updates the pre-ADR note
[2026-09-21-nested-interface-design.md](2026-09-21-nested-interface-design.md),
which holds the motivation (§1 to §3) and the rejected alternative. Where the
two differ, this document wins.

## 1. Intent

An interface member can name another interface, so that a fixed set of instances
of one interface (the five widgets of a screen, the left and right doors) is
declared once, and each instance has its own channels, its own sequence counter
and its own `commit`. Today the author has to unroll the members by hand or put
an array in a payload, and both lose per-instance coherence (note §1, §2).

0.24.0 is the next declared minor and carries breaking changes. The owner
decided on 2026-11-26 to **lock the language surface only** in this release:
contracts with nested members can be written, checked, locked and diffed, and no
output is generated from them yet. The Rust face and the bounded form are later
stories.

## 2. Goals, non-goals, anti-goals

Goals:

- A contract with a named member (`slot0 : Widget`) and an indexed member
  (`slots : [Widget; 5]`), in an interface and in an inline service shape, is
  parsed, formatted, checked, locked, lowered to the IR and diffed.
- Each instance has its own interface number in the unit's `interfaces.lock`.
- Every code generator and the catalog descriptor refuse a nested member with
  one diagnostic that says it is not generated yet.
- An ADR records the surface and amends ADR-0015 decisions 16 and 17.

Non-goals (later stories):

- The Rust face: accessors, `InterfaceNo` by value, `Provider` composition (note
  §4.6).
- The bounded form `[Widget; 0..5]` (note §4.8).
- Listing nested instances in the catalog descriptor, the deployment descriptor,
  or the codegen request.
- Nesting deeper than one level.

Anti-goals (a failure even if it works):

- Any change to a port trait, to `ridl-rt` or to `ridl-loopback`. The port key
  stays (interface number, ordinal).
- A binary format (catalog, deployment descriptor, codegen request) that fixes
  how instances appear before something generates code against it.
- A contract without nested members whose IR, lock, catalog or diff output
  changes in any byte.

## 3. Constraints

- The lock is per unit, keyed by catalog name (ridl reference §11). An entry is
  never removed or renumbered; retiring keeps the line.
- Provisional numbers are taken from `next` upward in byte order of the key over
  the whole unit (§11).
- The IR schema change must be additive (ADR-0014).
- Frozen surfaces (ADR-0029): any dump under `freeze/` that changes is a flagged
  break and goes into the release notes.
- Shipped docs describe the system as built: the book states that nested members
  are not generated yet, with the tracking issue.

## 4. Approaches

The build approach was settled by the note the owner took on 2026-10-26 and is
not reopened here:

- **Chosen: one interface number per instance.** Each instance is an interface
  on the wire with the nested interface's ordinal space. No runtime change.
- Rejected: a third key component (an instance index) in the port key. It breaks
  every port trait (note §4.3).
- Rejected: a keyed or named instance list in the service (note §3).

The one new choice this document makes is what the catalog descriptor does:

- **Chosen (owner, 2026-11-26): refuse.** `ridlc build --emit catalog` emits the
  "not generated yet" diagnostic for a unit with a nested member, like the code
  backends. The catalog shape is designed with the Rust face.
- Rejected: list each instance as a flat catalog entry named by its path. It
  fixes the catalog format before anything consumes it, and grouping instances
  later would be a breaking catalog change.

## 5. The design

### 5.1 Surface

As note §4.1. A member line that starts with an identifier is a nested member:
`name : Interface` or `name : [Interface; N]`, with `N` an integer literal of 1
or more. It is legal in an `interface` body and in an inline `service` body,
mixed freely with interactions. The member carries no `@` timing, no contract
clause, and no attribute block. This is a new production: today `interface_body`
in `crates/ridl-syntax/src/parser.rs` dispatches only on `reserved` and the five
interaction keywords, and an identifier at the start of a line goes to error
recovery. An identifier becomes a new recovery sync point. The parser accepts an
annotation on the line, and the checker refuses it with the code of note §6, so
that the error names the member (decision of this design). A doc comment
attaches as it does to an interaction; the builder verifies the attachment code
covers the new line.

### 5.2 Rules

As note §4.2: depth 1 (the named interface may not itself nest), no cycle, no
timing or clause on the member, shared namespace with the interactions, a public
interface may not nest an `internal` one. The four diagnostic codes of note §6
are allocated in the RIDL-1xx band. The cycle code is allocated and tested
through a unit test of the checker, since it is unreachable at depth 1.

A nested member takes an ordinal in the outer interface's ordinal space, like
any member, so that adding, removing and tombstoning it follow the existing
member rules (`reserved`).

### 5.3 Lock keys

An instance's key is the outer interface's lock key followed by the member name
and, for the indexed form, the index: `cluster.Screen.slot0`,
`cluster.Screen.slots.0` to `cluster.Screen.slots.4`, and for an inline shape
`service:veh.body.doors.left`. The index segment is decimal, starting at 0.
(Path form chosen over `slots[0]`: it matches the channel address.)

**The key type.** `LockKey` in `crates/ridl-core/src/interface_lock.rs` has two
variants, `Interface` and `Service`, and accepts only identifier segments. An
instance key is a third variant, `Instance`, holding the outer key, the member
name and the optional index; the reader accepts a decimal segment only in that
position, and the writer, the merge driver, the RIDL-409 and RIDL-410 messages
and the `--rename` and `--retire` flags handle it. This extends the lock format:
a toolchain older than 0.24.0 reports RIDL-410 on a lock that holds an instance
key. A lock with no instance key is byte-identical and readable by older
toolchains. The release notes state this; the workspace release pin (ADR-0036)
already keeps a workspace on one toolchain.

**Collision rule (new).** A key such as `cluster.Screen.slot0` can also be the
catalog name of an interface `slot0` in a source package `….cluster.Screen`:
nothing refuses a lowercase interface name or an uppercase source-package
segment today. The checker refuses a unit in which an instance key equals the
catalog name of a declared interface, with a new error code, and the lock treats
the two key kinds as one namespace. Enforcing a naming convention instead was
rejected because it is a breaking change of its own.

Allocation, provisional numbering, `--rename` and `--retire` work per key as
today. Raising the count allocates new keys; lowering it leaves live entries
with no declaration, which is RIDL-409, resolved with `--retire` per index.
Renaming a member is one `--rename` per key;
`ridl lock --rename
cluster.Screen.slots=cluster.Screen.panels` renames every
index key under the prefix in one command. The outer interface's own `--rename`
carries its instance keys with it.

### 5.4 IR

One new member kind on `Interface.interactions` (or the field the builder finds
holds the members): the member name, its ordinal, the referenced interface by
its qualified name, the count (absent for the named form), and the interface
number and provisional flag of each instance in index order. Additive to the
current schema; a contract without nested members lowers byte-identically.

**Instance numbers count wherever interface numbers count.** The baseline checks
(RIDL-411 for a provisional number, RIDL-412 for a published number that
disappeared) and `ridl diff`'s matching by number today collect numbers from the
IR `Interface` messages. Both gain an instance-aware path that also reads the
numbers of the new member kind, so `ridl baseline` refuses a provisional
instance number and a lowered count that was not retired is RIDL-412. This is
its own task in the plan.

### 5.5 Addressing

ADR-0015 decision 16 is amended from "always `service.member`" to a path below
the service whose length is bounded by the nesting depth:
`ui.screen.slots.2.data`, `ui.screen.slot0.data`, `ui.screen.activeSlot`. The
amendment also states that a nested interface's members are not in the outer
scope, so decision 16's rule on a member name duplicated across a service's
interfaces does not reach the instances. Decision 17 is unchanged in letter (a
binding keys ordinal spaces on unit and interface number); only the allocation
rule gains the instance case.

### 5.6 `ridl diff`

As note §4.5, with one row per indexed member that states the count:

- count raised: compatible; count lowered: breaking;
- named member added: compatible; removed: breaking, as any member;
- the referenced interface changed: breaking;
- a change inside the nested interface is reported once, against that interface,
  not once per instance.

New categories are added where the existing ones do not fit; each gets an
`ridl explain` entry.

### 5.7 Generators and the catalog

Every code generator in the workspace (Rust, TypeScript, proto, FlatBuffers,
podbuf) and `--emit catalog` emit one shared error diagnostic, "nested interface
members are not generated yet (driftsys/ridl#N)", naming the member, and write
nothing for that unit. A unit with no nested member is unaffected. The refusal
sits at the build entry point, before any backend runs: `ridl build` of a system
whose services nest members stops with the same diagnostic and writes no system
artifact, crate or deployment descriptor, so nothing is ever partly built. The
codegen plugin request (`Model`) does not carry the new kind; a plugin never
sees a nested member because the build stops first. The deployment descriptor
format is untouched (rsdl keys on interfaces, note §5).

### 5.8 Tooling

`ridl-fmt` lays out the new line; `ridl-lsp` gives hover and go-to-definition on
the referenced interface; `ridl-mcp`'s `ridl_list_interactions` lists the nested
member with its kind; `ridl_references` finds the reference.

### 5.9 Records

- ADR-0037 (next free number; builder confirms): the surface, the rules, the
  lock keys and collision rule, the catalog refusal, and the amendments to
  ADR-0015 decisions 16 and 17 with dated paragraphs there. It answers note §8:
  path form; one diff row with a count; book guidance says both per-instance
  members and an index parameter are legal, with no preference.
- ridl language reference §11 (lock keys), §14 (members and addressing), §15
  (diff); the book's interface chapter with a verified example; the ROADMAP row.
- The 2026-09-21 note and this document are archived when gardened.

## 6. Left to the builder

- The exact IR field placement and field numbers.
- Diagnostic code numbers and diff category names.
- Whether `ridl lock --rename` prefix renaming needs a flag or follows from the
  existing syntax.
- Story split. Suggested: (1) ADR and reference text; (2) syntax, fmt, sem
  rules; (3) lock key variant and IR; (4) baseline and number matching over
  instances; (5) diff, build refusal, LSP and MCP, book.
