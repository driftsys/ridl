# ADR-0037 — Nested interface members

## Status

_Accepted_ — 2026-11-28. Written from the owner's decisions of 2026-10-26 (the
build approach) and 2026-11-26 (lock the language surface only in the next
declared minor, and refuse the catalog descriptor), and from the approved design
for driftsys/ridl#1084. The documents in "Documents amended" are changed with
the acceptance of this record, in the pull request that builds it.

Scope: the language surface of an interface member that names another interface,
its rules, its identity on the wire, its lock keys, its evolution verdicts and
its refusal by the generators that do not generate it. It amends
[ADR-0015](ADR-0015-qos-absorption-and-rpc-bounds.md) decisions 16 and 17. A
nested member is generated for the Rust face, the TypeScript client, the catalog
and the deployment descriptor; the proto3, FlatBuffers and podbuf emits accept
it and write nothing for it. The next paragraph says what refuses it.

Not every generator accepts the member: the IR dumps, `codegen-model`,
`codegen-request`, `catalog`, `rust`, `typescript`, `proto`, `flatbuffers`,
`podbuf` and `deployment` accept it, and every codegen plugin whose table does
not set `nested-members = true` refuses it (decision 7; amended by
[ADR-0038](ADR-0038-nested-members-rust-face.md)).

**Amended 2026-12-10 by [ADR-0038](ADR-0038-nested-members-rust-face.md):** the
Scope, the Context, decisions 4 and 7, two alternatives and three bullets of the
Consequences. The IR dumps, `ridl build --emit rust`, `catalog` and
`codegen-model` accept a nested member, the rsdl lowering accepts a system whose
service lists an interface that nests, and RIDL-167 is raised only for the emits
that do not generate the member yet. RIDL-168 refuses a stream member or an
upload of a nested interface in a `rust` build. The Rust face gives a view of an
instance its own `commit` (2026-12-12, below). Each place amended by ADR-0038
carries a dated paragraph, except the Scope and the first bullet of the
Consequences, which are rewritten in place to state the current behaviour.

**Amended 2026-12-12 (driftsys/ridl#1518).** The Rust face gives a view of an
instance its own `commit`, which publishes only that instance on a runtime that
overrides `commit_interface` (decision 4; `ridl_rt_timed::Timed` does not).

**Amended 2026-12-17 (driftsys/ridl#1522).** The `typescript` emit accepts a
nested member and generates an accessor and a client view of each instance of a
member whose interface has a client class. A `typescript` build draws RIDL-168
when a declared interface nests an interface that has a stream member or an
upload, or that another package declares
([ADR-0038](ADR-0038-nested-members-rust-face.md), decision 1).

**Amended 2026-12-23 (driftsys/ridl#1486).** The `typescript` emit generates the
nested members of an inline service body too, and raises RIDL-168 for them on
the same terms as for a declared interface
([ADR-0038](ADR-0038-nested-members-rust-face.md), decision 1). The sentences on
RIDL-168 in a `typescript` build that name a declared interface apply to an
inline service body as well.

**Amended 2026-12-22 (driftsys/ridl#1540).** The `typescript` emit generates a
nested member whose interface another package of the unit declares. A
`typescript` build with `codec = true` draws RIDL-168 for one only when that
package gets no codec module, because the codec module of the outer interface
imports it ([ADR-0038](ADR-0038-nested-members-rust-face.md), decision 1).

**Amended 2026-12-22 (driftsys/ridl#1516).** The Rust face generates a stream
member and an upload of a nested interface, so a `rust` build no longer draws
RIDL-168 for them. A `typescript` build still draws it, and the message links
driftsys/ridl#1552 ([ADR-0038](ADR-0038-nested-members-rust-face.md), decision
1).

**Amended 2026-12-22 (driftsys/ridl#1552).** The TypeScript client generates a
stream member and an upload of a nested interface, so no build draws RIDL-168
for them ([ADR-0038](ADR-0038-nested-members-rust-face.md), decision 1).

**Amended 2026-12-17 (driftsys/ridl#1526).** `--emit codegen-request` accepts a
nested member, and a codegen plugin is sent one when its table sets
`nested-members = true` (decision 7; ADR-0038 decisions 1, 2 and 10).

**Amended 2026-12-17 (driftsys/ridl#1527).** `ridl build --emit deployment`
accepts a nested member and lists each instance of a deployed interface in the
deployment descriptor (decision 7; ADR-0038 decisions 1 and 10, and
[the deployment descriptor record](../design/deployment-descriptor.md)).

**Amended 2026-12-24 — decision 8, what `ridl diff` compares of a remote
package.** Decision 8 carries the dated note.

## Context

A contract sometimes needs the same interface several times under one service: a
screen that shows five widgets, a vehicle with a left door and a right door.
Each instance needs its own channels, its own sequence counter and its own
`commit`, so that a change to one instance does not republish the others. The
language cannot say this. A service's interface list is a set (ridl §14.5), so
the same interface named twice is RIDL-145. The author unrolls the members by
hand, or puts an array in a payload, and both lose per-instance coherence.

The owner settled the build approach on 2026-10-26: each instance is an
interface on the wire, with its own interface number and the nested interface's
ordinal space, so that the port key `(interface number, ordinal)` stays as it
is. The owner decided on 2026-11-26 to ship the language surface first. A
contract with nested members can be written, formatted, checked, locked, lowered
to the IR, baselined and diffed, and every code generator refuses it with one
diagnostic. The Rust face, the bounded form and the instance listing in the
descriptors are later records.

**Amended 2026-12-10 (ADR-0038).** That later record is ADR-0038: the Rust face
and the instance listing in the descriptors are built, and only the emits that
do not generate the member yet and the codegen plugins refuse it. The bounded
form is still a later record. Amended 2026-12-17 (driftsys/ridl#1526): a codegen
plugin refuses it only when its table does not set `nested-members = true`.

The pre-ADR note
[2026-09-21-nested-interface-design.md](../wip/2026-09-21-nested-interface-design.md)
holds the motivation and the rejected alternatives. The design
[2026-11-26-nested-interface-members-design.md](../archive/2026-11-26-nested-interface-members-design.md)
narrows it, and this record states what the two decided.

## Decisions

1. **A member line that starts with an identifier is a nested member.** The
   named form is `name : Interface`. The indexed form is
   `name : [Interface; N]`, with `N` an integer literal from 1 to 255, a ceiling
   that a later record may raise without breaking a contract. A nested member is
   legal in an `interface` body and in an inline `service` body, mixed freely
   with interactions. It carries no `@` timing and no attribute block. A doc
   comment attaches to it as it does to an interaction. The parser accepts a
   timing and an attribute block on the line, a contract clause
   (`[require ...]`) included, only so that RIDL-161 names the member.

2. **Seven rules, each with one code.** The checker applies them to every nested
   member:
   - **RIDL-159** — the nested interface may not itself have a nested member.
     The depth is one level, as a stated limit and not as a property of the
     design: raising it later is additive, because a contract legal at depth 1
     stays legal at depth 2.
   - **RIDL-160** — a nested interface may not reach itself through nested
     members. At depth 1 the rule cannot fire from source, so a unit test of the
     checker covers it, and the code exists so that raising the depth finds the
     check in place.
   - **RIDL-161** — a nested member carries no `@` timing and no attribute
     block. Both belong to the interactions of the named interface.
   - **RIDL-162** — a public interface, or an inline service shape, may not nest
     an `internal` interface. This mirrors RIDL-143, which refuses a service
     that lists an `internal` interface; an inline shape is public contract
     surface and takes the same rule.
   - **RIDL-163** — a nested member name starts with an ASCII lowercase letter.
     The rule is new and costs nothing now, while a later restriction would be
     breaking. It keeps member names in the `camelCase` convention of
     interactions, apart from the `CamelCase` names of services and interfaces.
   - **RIDL-164** — the type of a nested member is an interface name, or
     `[Interface; N]`. A struct name, a primitive and any other type expression
     are refused here.
   - **RIDL-165** — the count `N` is an integer literal from 1 to 255, so a
     count of 0 or above 255 draws this code. The bounded form
     `[Interface; 0..5]`, which a later record defines, is a syntax error until
     then, because the grammar takes one integer literal as the count. The
     parser cannot tell an interface name from a type name, so it applies this
     rule to any bracket that holds a single name followed by `;`; another array
     or map form with a range bound reaches RIDL-164.

   The member shares the body's namespace with the interactions, so the
   duplicate-name rule of the body (RIDL-402) applies unchanged. The members of
   the nested interface do not enter the outer scope: `Screen.data` does not
   exist, and `Screen.slots.2.data` does.

3. **A nested member takes an ordinal in the outer interface's ordinal space,
   carries no channel, and the rsdl route table skips it.** The member counts
   like any other member, so that adding, removing and tombstoning it follow the
   `reserved` rules of ridl §11 and a later insertion or reorder is the same
   wire break it is for an interaction. It is the one wire choice of this record
   that cannot be undone, because a locked ordinal is never reused. The member
   has no payload and no timing, so nothing is published under it; the ordinals
   of the nested interface's own interactions are in the instance's ordinal
   space and never in the outer one.

4. **One interface number per instance.** Each instance of a nested member is an
   interface of the unit, with an entry in the unit's `interfaces.lock` and with
   the ordinal space of the nested interface. Nothing in the runtime changes:
   the per-interface sequence counter and `commit` become per instance.
   - **The key.** An instance's key is the outer interface's lock key, then the
     member name, then for the indexed form the index in decimal from 0:
     `cluster.Screen.slot0`, `cluster.Screen.slots.0` to
     `cluster.Screen.slots.4` and, for an inline shape,
     `service:veh.body.Doors.left`. The lock keeps one textual key kind. The
     interface key grammar accepts a trailing decimal segment, only after an
     identifier segment. Whether a key names an instance is derived from the
     declarations by the checker, because a retired entry has no declaration to
     read it from.
   - **Ownership.** A retired entry belongs to the source package its key names,
     when the unit has that package, whatever the key is. Otherwise, in a unit
     that declares a nested member, a retired key with the form of an instance
     key belongs to the source package of its outer interface: a member segment
     that starts with a lowercase letter (RIDL-163), under an outer key that the
     lock still holds. Every other retired entry falls to the anchor package, as
     it did before nested members existed, so a unit without a nested member
     places its retired entries unchanged. An instance key under a `service:`
     key follows the existing rule for `service:` keys and belongs to the anchor
     package.
   - **Provisional order.** The instance keys of one member take provisional
     numbers in numeric index order, so `slots.2` comes before `slots.10`. Byte
     order of the key then applies between keys, as ridl §11 states today.
   - **No order after locking.** Locked instance numbers are neither contiguous
     nor ordered by index: the lock allocates each key when it first appears, so
     raising a count later takes the next free numbers. A reader of the numbers,
     the later Rust face included, reads them from a table and never computes
     one from an index.
   - **Raising and lowering a count.** Raising the count allocates one entry per
     new index. Lowering it leaves live entries with no declaration, which is
     RIDL-409, and the author resolves each one with `ridl lock --retire`.

   **Amended 2026-12-10 (ADR-0038).** The rule stands for the language. The Rust
   face shares one port among the views of one face, and gives a view its own
   `commit`, which publishes only that instance on a runtime that overrides
   `commit_interface` (driftsys/ridl#1518, amended 2026-12-12 in ADR-0038;
   `ridl_rt_timed::Timed` does not). "Nothing in the runtime changes" holds for
   the port key and the port traits, whose signatures do not change, but
   `ridl-rt` gains items: `Interface::NESTED`, `NestedInstance`,
   `InterfaceUse::instance`, `port::Borrowed` and `ReadError::Borrowed`
   ([ADR-0021](ADR-0021-ridl-rt-0.1-api-and-release.md) amendment 24), and the
   provided method `SignalWriter::commit_interface` (the 2026-12-12 amendment of
   ADR-0021 decision 11).

5. **The lock keys are one namespace, and the member name is lowercase.** A key
   such as `cluster.Screen.slot0` can also be the catalog name of an interface
   `slot0` in a source package `cluster.Screen`, because nothing refuses a
   lowercase interface name or an uppercase source package segment. A unit in
   which an instance key equals any other lock key of the unit draws
   **RIDL-418**, reported on the nested member. RIDL-163 does not prevent this
   collision, because a lowercase interface name is legal; RIDL-418 does.
   Enforcing a naming convention for interfaces and packages instead was
   rejected because it would be a breaking change of its own.

6. **`--rename` and `--retire` accept a prefix, with no new flag.** The existing
   flags and their `OLD=NEW` syntax are extended, and this record adds the
   behavior: `--rename cluster.Screen.slots=cluster.Screen.panels` renames every
   index key under the prefix, and `--retire cluster.Screen.slots` retires each
   index key under it that the source no longer declares. The `--rename` of an
   outer interface carries a live key under it only when the source declares the
   key's new key as an instance of the new outer interface. The `--retire` of an
   outer interface carries no key under it, because the source no longer
   declares the outer interface and so cannot show which keys are its instances.
   A live key that an outer edit cannot carry, an orphaned key of a removed
   lowercase interface `Screen.legacy` included, makes `ridl lock` exit 2 and
   write nothing; the author retires that key with its own `--retire` first. The
   design left the question of a new flag open; extending the existing syntax
   answers it. The [CLI reference](../book/cli-reference.md#ridl-lock) states
   the behavior of the two flags.

7. **Every generator, the catalog emit and the rsdl lowering refuse a nested
   member with RIDL-167.** The message says that nested interface members are
   not generated yet and links driftsys/ridl#1512, which tracks the Rust face.
   At the build entry point it names the member; in the rsdl lowering it names
   the service, on its `offers` line, and the interface that nests. The refusal
   sits at the build entry point, before any backend runs, so `ridl build` of a
   unit or of a system that holds a nested member writes nothing: no code, no
   catalog, no system artifact, no deployment descriptor. The refused emits are
   the Rust, TypeScript, proto, FlatBuffers and podbuf backends,
   `--emit catalog`, `--emit codegen-model`, `--emit codegen-request`,
   `--emit deployment`, every codegen plugin, and the system lowering, which
   also refuses in `ridl check` and `ridl diff`. The rsdl route and region
   tables have no place for instance numbers yet, a component's `requires` is
   not satisfied by an instance (RSDL-403), and an instance does not count as
   listed for RSDL-408. **IR emits are not refused**: `ridl baseline` and
   `ridl diff` need them, so the IR shape of the member is fixed in this release
   even though no generator reads it. The codegen plugin request does not carry
   the member, because the build stops before a plugin runs.

   **Amended 2026-12-10 (ADR-0038).** RIDL-167 is raised only for an emit that
   does not generate a nested member yet: `typescript`, `codegen-request`,
   `deployment` and every codegen plugin (amended 2026-12-12 by ADR-0038:
   `proto`, `flatbuffers` and `podbuf` accept the member; amended 2026-12-17:
   `typescript` accepts it too). The message names the first such emit and still
   links driftsys/ridl#1512. The IR dumps, `codegen-model`, `catalog` and `rust`
   accept the member, and a build that asks for an accepted and a refused emit
   at once writes nothing. A `rust` build raises RIDL-168 for a stream member or
   an upload of a nested interface, and for a nested member whose interface the
   Rust emitter skips (amended 2026-12-22, driftsys/ridl#1516: the `rust` build
   generates a stream member and an upload of a nested interface, and raises
   RIDL-168 only for a nested member whose interface the Rust emitter skips).
   The rsdl lowering no longer refuses: `ridl check`, `ridl diff` and
   `ridl build` accept a system whose service lists an interface that nests,
   routes and regions stay at the outer interface, and RSDL-403 and RSDL-408 are
   unchanged. An instance is still not satisfied by `requires` and does not
   count as listed.

   **Amended 2026-12-22 (driftsys/ridl#1552).** A `typescript` build with
   `codec = true` generates a stream member and an upload of a nested interface
   too.

   **Amended 2026-12-17 (driftsys/ridl#1526).** `codegen-request` accepts a
   nested member, and a codegen plugin is refused only when its
   `[backend.<language>]` table does not set `nested-members = true`, so
   `typescript` is the only emit that stays refused (ADR-0038 decisions 1 and
   10). A request written for a plugin whose table sets the key carries the
   nested slots of the model; the sentence of decision 7 that the request does
   not carry the member held until then.

   **Amended 2026-12-17 (driftsys/ridl#1527).** `ridl build --emit deployment`
   accepts a nested member and lists each instance of a deployed interface in
   the deployment descriptor (ADR-0038 decisions 1 and 10, and
   [the deployment descriptor record](../design/deployment-descriptor.md)); the
   emits that stay refused are `typescript`, `codegen-request` and every codegen
   plugin.

   With the entries of driftsys/ridl#1522 and #1526 above, every in-tree emit
   accepts a nested member from 2026-12-17, and a codegen plugin whose table
   does not set `nested-members = true` is the only refusal left.

8. **A nested member names an interface of its own unit.** A reference to an
   interface of another unit draws **RIDL-166**. `ridl diff` treats a remote
   package as context and does not compare it, so a breaking change in a remote
   nested interface would change the outer unit's wire with no diff row.
   Allowing the reference later, with the change attributed to the consumer's
   member path, is additive.

   _Amended 2026-12-24._ `ridl diff` compares the remote declarations that a
   workspace uses ([ADR-0031](ADR-0031-podbuf-projection-rules.md) decision 13),
   but not the interfaces of a remote package. The reason for RIDL-166 is that
   second limit.

9. **`ridl diff` reports a change of a member as one row, with the count.** A
   change of the member itself (its count, its name, its target, its removal) is
   one row at the member's path. The number of each instance is compared as an
   interface number is, so a frozen or changed instance number is a row at the
   instance's path, `slots.2` for an index. An instance number that the change
   drops and the lock does not retire (an index of a lowered count, an instance
   of a member removed under a `reserved` tombstone, an instance of a retired
   outer interface) is a breaking `decl_removed` row at the instance's path, and
   a lowered count or a tombstoned indexed member then has no row at the
   member's path. The verdicts follow the retirement doctrine of ADR-0015
   decision 19: the diff judges wire identity, and a retired interface or
   interaction is compatible.
   - Count raised: compatible.
   - Count lowered with every removed index retired in the lock: compatible.
     Without the retirement: breaking.
   - Named member removed with a `reserved` tombstone and its keys retired:
     compatible. Otherwise: breaking.
   - Member renamed with `ridl lock --rename`, numbers and ordinal kept:
     compatible.
   - A switch between the named and the indexed form: a removal plus an
     addition, never a rename.
   - The referenced interface changed: breaking.
   - A change inside the nested interface: reported once, against that
     interface, and not once per instance.
   - The first nested member added to an interface that another interface nests:
     compatible on the wire, and the nesting interface fails the depth rule
     (RIDL-159). The diff reports it in the class "compatible on the wire,
     visible in source", and its `ridl diff --explain` entry says why.

   Each new category has a `ridl diff --explain` entry. The names of the
   categories are the implementation's.

10. **Answers to the open questions of the note.**
    - The key spells an index as a path segment (`slots.2`), not as `slots[2]`.
      It matches the address of a channel.
    - `ridl diff` presents a change of an indexed member as one row with a
      count, and not as one row per index. An instance whose number changes, or
      whose number the change drops without a retired entry, is a row at that
      instance's path (decision 9).
    - Guidance may use a screen-level command that takes an index parameter, or
      one command per instance, which is what the nested form produces. Both are
      legal and the language states no preference.

## Alternatives considered

- **A third key component, the instance index, in the port key.** It would make
  every port trait in `ridl-rt` change, and it would be a breaking change of the
  runtime for a language feature. One interface number per instance gives the
  same wire identity with no runtime change.

  **Amended 2026-12-10 (ADR-0038):** the port traits and the port key do not
  change, but the Rust face of an instance adds items to `ridl-rt`
  (`Interface::NESTED`, `NestedInstance`, `InterfaceUse::instance`,
  `port::Borrowed` and `ReadError::Borrowed`), each of them additive
  ([ADR-0021](ADR-0021-ridl-rt-0.1-api-and-release.md) amendment 24), and the
  provided method `SignalWriter::commit_interface` of the 2026-12-12 amendment
  of ADR-0021 decision 11.
- **A keyed or named instance list in the service**
  (`service ui.Screen : Screen, slots : [Widget; 5]`). It changes rsdl, where
  `requires Widget` would need an instance path and RSDL-403 and RSDL-408 a new
  rule, for the same wire result; it repeats the set of slots in every service
  that wants it; and it splits a hybrid contract into two entries that a
  consumer has to know belong together. The note holds the full argument.
- **A new `LockKey` variant for an instance.** A retired entry has no
  declaration, so a variant could not be told from the text of the key, and
  `cluster.Screen.slot0` is already a valid interface key. One textual key kind,
  with the meaning derived from the declarations, avoids two readings of one
  text.
- **The index as `slots[0]`.** It matches the type syntax. The path form matches
  the address of a channel, `ui.Screen.slots.2.data`, and needs no bracket in a
  lock line, so it was chosen.
- **Listing each instance as a flat catalog entry named by its path.** It fixes
  the catalog format before anything consumes it, and grouping the instances
  later would be a breaking catalog change. The catalog emit refuses instead
  (decision 7), and the catalog shape is designed with the Rust face.

  **Amended 2026-12-10 (ADR-0038):** the catalog shape designed with the Rust
  face is this one, one row per instance, with a back reference to the outer
  interface so that a later grouping stays additive.
- **Enforcing a naming convention instead of the lowercase rule and RIDL-418.**
  A rule on interface names or on source package segments is a breaking change
  of its own, and the collision it avoids is rare. The collision check and a
  rule on the new name only add no break.
- **Allowing a nested member to name an interface of another unit now.** The
  diff would miss a breaking change of that interface (decision 8).

## Consequences

- **The lock format is extended.** A toolchain at 0.24.0 or older reads an
  indexed key as malformed and reports RIDL-410, and reads a named-form key as
  an entry with no declaration and reports RIDL-409. A lock with no instance key
  is byte-identical, and so are the IR, the catalog and the diff of a contract
  without nested members. The release notes state the extension, and the
  workspace release pin of [ADR-0036](ADR-0036-workspace-toolchain-pins.md)
  keeps a workspace on one toolchain.
- **The ordinal a nested member takes is permanent.** A removed member keeps its
  ordinal under a `reserved` tombstone, as any member does.
- **Instance numbers count wherever interface numbers count.** The baseline
  checks RIDL-411 and RIDL-412 and the number matching of `ridl diff` read the
  numbers of instances too, so `ridl baseline` refuses a provisional instance
  number. A lowered count whose removed indexes keep live lock entries is
  RIDL-409, at which `ridl baseline` stops; when their lock lines were deleted
  instead, the lost numbers are RIDL-412.
- **A contract with a nested member is built for some emits.** The IR dumps,
  `codegen-model`, `codegen-request`, `catalog`, `rust`, `typescript`, `proto`,
  `flatbuffers`, `podbuf` and `deployment` accept it; every codegen plugin whose
  table does not set `nested-members = true` refuses it (decision 7). The Rust
  face reaches each instance of a nested member whose interface has a signal, an
  event, a command or a query, and the descriptors and the catalog descriptor
  list every instance, and the deployment descriptor lists each instance of a
  deployed interface ([ADR-0038](ADR-0038-nested-members-rust-face.md)); the
  TypeScript client reaches each instance of a member whose interface has a
  client class. The proto3, FlatBuffers and podbuf outputs write nothing for the
  member. The Rust face also reaches each stream member and each upload of a
  nested interface (driftsys/ridl#1516), and so does the TypeScript client
  (driftsys/ridl#1552). The bounded form `[Interface; 0..N]`, nesting deeper
  than one level and a nested member that names an interface of another unit are
  later records. Each is additive.
- **The Rust face follows option C of driftsys/ridl#1512.** A component provides
  and requires the outer interface only, as rsdl wires it. The outer face holds
  one inner face per instance, and each inner face reads its interface number
  from a field that the outer face sets, so an instance is reached by a run-time
  index. `ridl_rt::contract::Interface` gains a constant with an empty default
  that lists the instance numbers; `cargo semver-checks` in the freeze gate
  accepts that addition. The attach binds are unchanged, and the attach table
  and the catalog descriptor list each instance number as generated data.
  `ridl_rt_timed::Timed` and `TimedConsumer` compared a write with the interface
  number of their type, so they had to also admit the instance numbers. The
  issue holds the comparison with the two rejected options.

  **Amended 2026-12-10 (ADR-0038).** Built as described, with these specifics:
  the outer face holds no inner face, and each accessor builds a view of an
  instance when it is called; the constant is `Interface::NESTED`, a list of
  `ridl_rt::contract::NestedInstance` (number, catalog row name, members); an
  inner face is a view over `ridl_rt::port::Borrowed`, which borrows the outer
  face's port for one port call at a time; the catalog lists one ordinary
  interface row per instance, with a `nested_in` back reference, and not the
  grouped form; the attach table lists one row per instance with the outer
  interface's role. `ridl-rt-timed` did not cover instances yet.

  **Amended 2026-12-16 (ADR-0038, driftsys/ridl#1528).** `ridl_rt_timed::Timed`
  and `TimedConsumer` cover the instances that `Interface::NESTED` lists: one
  `Timed` admits and times the outer number and every instance number, and the
  consumer watches the signals of every number and subscribes the events of each
  number that has an event.
- **Shipped documents state the limit.** The book chapter on nested members says
  that nested members are not generated yet and links driftsys/ridl#1512.

  **Amended 2026-12-10 (ADR-0038).** The book chapter says what is generated for
  a nested member, and links driftsys/ridl#1516 for streams and uploads and
  driftsys/ridl#1518 for per-instance commit, which the Rust face now has.

## Documents amended

| Document                                                                | Change                                                                                                                   |
| ----------------------------------------------------------------------- | ------------------------------------------------------------------------------------------------------------------------ |
| ridl reference §11, §14.1, §14.5, "Composing interfaces", §16.4, App. C | the nested member, its lock keys and ownership, its rules and codes, its addressing, its evolution verdicts, the grammar |
| family overview §2, §5                                                  | the ADR row in the inventory; decision ledger row 46                                                                     |
| ADR-0015 Status, decisions 16 and 17                                    | dated amendment paragraphs: the address gains a path below the interface; the allocation rule gains the instance case    |
| ADR index                                                               | the entry for this record, and the amendment note on ADR-0015                                                            |

## References

- driftsys/ridl#1084 — the issue.
- [ADR-0002](ADR-0002-module-system.md) §1 — the unit and the manifest.
- [ADR-0014](ADR-0014-ir-encodings.md) — the additive IR rule.
- [ADR-0015](ADR-0015-qos-absorption-and-rpc-bounds.md) decisions 12 to 17
  and 19.
- [ADR-0034](ADR-0034-service-declaration-names.md) — the `CamelCase` service
  name, RIDL-142 and the `service:` lock key.
- [ADR-0036](ADR-0036-workspace-toolchain-pins.md) — the release pin.
