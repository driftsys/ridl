# Compatibility per interface: design

Status: approved by the maintainer on 2026-12-31, after three reviews.
Implemented by driftsys/ridl#1669, #1670, #1672, #1675, #1677, #1678, #1679 and
#1681. Archived on 2027-01-02. Issues: driftsys/ridl#1537, driftsys/ridl#679,
driftsys/ridl#704.

The implementation differs from this text in these points:

- `AttachError::InterfaceRefused` does not name the interface: a field would
  have broken the frozen API of `ridl-loopback`.
- Opening a strict enum is not the only change that does not compose. Lowering
  the count of a nested member is another one.
- `ridl diff` also reports each other change of a body beside an added or
  removed member (driftsys/ridl#1672). The history needed this verdict.
- A rename of a service with an inline body restarts the list of its interface,
  because `ridl diff` reports the service as removed.
- A breaking change, or one that does not compose, restarts a list only when the
  hash of the interface moved. A proved podbuf break, a remote struct held
  inline that became another kind of declaration, and missing remote evidence
  end it in every case.
- The port restricted to one interface checks only the interface for the wake of
  an event or a claim. It forwards the other interests of `Wakeable::wake_on`
  and `Clock::now` for both sides, because these name no interface.
- The test vectors are three files, not one. `rules.json` holds tables of
  hashes, `sources.json` holds pairs of source trees and `history.json` holds
  chains of versions. No vector covers a port used for another interface or in
  the other role: the tests of `ridl-rt` and `ridl-loopback` do.

## Why

An app and the platform it attaches to are released at different dates. The app
must keep working while the interfaces **it uses** stay compatible, whatever
happens to the rest of the unit.

Today one hash and one `compatible` list cover a whole unit (ADR-0014 decision
15). Two cases are refused and must be accepted:

1. An older app, a newer platform, and a breaking change in an interface the app
   does not use. The interface it does use may also have had compatible changes.
2. A newer app, an older platform, and no change in the interfaces the app uses.

## Goals

- The two cases above are accepted.
- Application code does not change. Generated tables carry the new values.
- Every runtime applies one rule, written and tested once in this repository.

## Non-goals

- A newer app that uses an interface the older platform has in an older version.
  The app would call members the platform does not have.
- A change of the WebSocket frame. Its `attach` keeps the unit rule until a
  later frame version carries the interface hashes.
- A change of the catalog hash or of the unit `compatible` list.

## The rule

An app states, for each interface it uses, the interface number, its hash and
its role. The platform answers for each interface separately:

| Interface on the platform                      | App requires it | App provides it, both, or an unknown role |
| ---------------------------------------------- | --------------- | ----------------------------------------- |
| same number, equal hash                        | accepted        | accepted                                  |
| same number, app's hash in the compatible list | accepted        | refused                                   |
| same number, any other hash, or no hash        | refused         | refused                                   |
| number absent or retired                       | refused         | refused                                   |

A refused interface does not refuse the others. The error names the interface
and appears when a port is opened for it. "No hash" never equals anything.

**The order of the checks,** for each catalog:

1. The catalog hashes are equal: every interface is accepted, in every role.
2. Both sides carry interface hashes: the table above.
3. Otherwise: the rule the runtime applies today, unchanged.

Rules 2 and 3 are never mixed inside one catalog. In a table that carries
hashes, an interface without one is refused.

**The port.** `producer::<I>` and `consumer_for::<I>` both apply the rule. The
port they return:

- reports the app's own `I::CATALOG`, because a generated face compares it for
  equality;
- refuses every operation on an interface number other than the one of `I` and
  of its nested instances, and every operation of the other role.

Without the second point, a port opened for an accepted interface would reach a
refused one. One adapter in `ridl-rt` does both, so that runtimes share it.

## The interface hash

SHA-256 over a domain prefix (`ridl.interface.v1` and a zero byte), then the
protobuf binary of the reduced unit of decision 15, restricted to one interface
shape, the shapes nested in it at any depth, and the declarations they reach.

- It covers the unit name, the catalog name, the number, the members with their
  limits, and every reached declaration, in other units too.
- `provisional` is cleared, on nested instances also. It describes the lock
  file.
- A nested instance has no hash and no list of its own. It is accepted when its
  outer interface is accepted. The outer hash covers the instance numbers.
- The prefix prevents a unit with one interface from having an interface hash
  equal to its catalog hash.

## The compatible list of an interface

**Compatible links do not always compose.** Opening a strict enum is compatible,
and appending a value to an open enum is compatible, but the two together are
breaking for the oldest reader. So a list restarts at a change that makes
readers more tolerant:

- each `Category` of `ridl diff` states whether it composes, in a match with no
  default, so that a new category must decide;
- a category that does not compose restarts the list. Known today:
  `enum_opened`.

**Every encoding is judged, always.** The encodings belong to the build of the
app, which the platform does not know. The list of the publishing manifest is
not used.

**Attribution.** A change concerns an interface when one of these holds, on the
old side or on the new side:

- its declaration is the interface, or the service that holds the inline shape;
- its declaration is reached by the interface;
- it concerns an interface nested in it, at any depth;
- it has no declaration, so it is a change to the package that declares the
  interface or to a package the interface reaches.

A change that cannot be attributed concerns every interface of the unit. When
the hash of an interface moved and no change is attributed to it, its list
restarts. An attribution error must cause a refusal, never an acceptance.

**When the list restarts.** Also at a breaking verdict, a proved podbuf break,
or missing remote evidence.

**Storage.** `ridl baseline` writes `<unit>.interfaces` beside
`<unit>.catalogs`: one line per hash, `<number> <64 hex digits>`, newest first
for each number. It is a separate file because an older `ridl` refuses an
unknown line in `<unit>.catalogs`. The list of an interface is used only when
its newest entry equals the hash computed from the published snapshot.

## The resolved names of a contract clause

Built in driftsys/ridl#1675. `import a.maxLevel as limit` and
`require level <= limit`: a change of `maxLevel`, or an import that moves to
another package, left both hashes and the verdict unchanged.

- The IR carries the expression tree of a clause in `Contract.tree`. A name that
  is a constant or an enum carries the canonical declaration it resolves to.
- Both hashes follow the canonical names. A name of another package is hashed as
  `@{package.Name}` in place of its spelling. The maintainer approved on
  2027-01-01 that the hash moves once for each unit whose clause names an
  imported constant or enum, or holds a name spelled like a declaration
  elsewhere. Every other clause is hashed as written.
- `ridl diff` reports a breaking change when a name of an unchanged clause
  resolves to another declaration, or becomes a signal or a parameter, and when
  a remote constant or enum that a clause names has a breaking change.
- A snapshot written before the tree existed keeps its published hash. The
  history restarts when the hash moved and the older text does not prove what a
  name meant. Against such a snapshot, `ridl diff` can still answer `identical`.

## What changes

| Part                 | Change                                                                                                        | Breaking                                              |
| -------------------- | ------------------------------------------------------------------------------------------------------------- | ----------------------------------------------------- |
| IR                   | clause tree on `Contract`                                                                                     | no                                                    |
| codegen model        | `hash` and `compatible` on `Interface`                                                                        | no                                                    |
| catalog descriptor   | `hash` and `compatible` at the end of the `Interface` table, optional                                         | no, for the file; **yes**, for the public Rust struct |
| `ridl-rt` descriptor | `Interface::HASH: Option<InterfaceHash>`, default `None`; copied to `InterfaceUse`                            | no                                                    |
| `ridl-rt` attach     | `PortSource::consumer_for<I: Interface>()`, whose default body calls `consumer(I::CATALOG)`; the port adapter | no                                                    |
| `ridl-descriptor`    | one function that applies the rule                                                                            | no                                                    |
| `ridl-loopback`      | its node applies the rule                                                                                     | no                                                    |
| CLI                  | `ridl baseline` writes, and `ridl build` reads, `<unit>.interfaces`                                           | no                                                    |

`PortSource::consumer` stays. `Component` calls `consumer_for` instead, so
application code keeps its calls. A source that does not override it keeps the
rule for a whole catalog.

`compatible` is in the formats from the first step, and empty until the lists
are built. The platform decides, so an app built before the lists exist benefits
from them without a new build.

## Test vectors

A published JSON file of cases, one per cell of the rule table and one per
attribution case, so that an implementation in another language gives the same
answers. Each case holds two source trees, the app's interfaces and roles, and
the expected verdicts.

The cases that must be refused matter most:

- a breaking change in a type that two interfaces share refuses both;
- a breaking change in a nested interface refuses the outer one;
- a changed constant in a clause, named directly and through an alias;
- a changed payload limit, with an equal shape;
- an app that provides an interface with a compatible addition;
- an interface removed, then its number held as retired;
- a stale `<unit>.interfaces` file;
- three versions in a chain: a strict enum, then open, then a value appended;
- a podbuf break in a unit whose manifest does not list podbuf;
- a port of an accepted interface used on a refused one, and in the other role;
- a role of both, and a table where one interface has no hash.

## Approaches

- **Chosen: hash and list per interface; the platform decides.** The rule is in
  one place, and a platform update can correct it.
- **The app decides from the platform's lists.** A larger answer, and an error
  in the rule stays in every released app.
- **Interface hash alone** (driftsys/ridl#1537 as filed). Refuses an app whose
  interface had a compatible change while another interface broke.
- **One unit per interface.** Needs no code, but the split must be right in
  advance, and shared types move to more units.

## Order of work

All in one release. Two lanes run in parallel, because they share no source
file.

- **H1. The released unit history.** It has two defects: it keeps a hash across
  an opened enum, and it judges only the encodings of the manifest. It gains the
  "composes" property, and an entry judged by an older `ridl` is not carried.
- **N1. The interface hash:** IR function, codegen model, descriptor.
- **N2. The Rust constants,** `consumer_for` and the port adapter. After N1.
- **N3. The test vectors, the rule function and the loopback node.** After N2.
- **C1. Clause tree with resolved names;** hash and diff follow it. After N1,
  because both change the reduction.
- **C2. The Rust backend renders the clauses** of driftsys/ridl#704. After C1.
- **L1. Verdict per interface, history file, `baseline` and `build`.** After H1,
  N3 and C1. First prove or refute with a fixture that a changed constant of a
  remote unit, reached only from a clause, moves the hash with no reported
  change.
- **R1. Records:** ADR-0014 decision 15, ADR-0008 decision 14, the book.

## Left to the builder

Names of the new Rust items, the layout of the vector file, and how the
reduction is shared between the unit hash and the interface hash. The unit hash
of every existing golden test must stay byte for byte the same, except for the
clauses listed in "The resolved names of a contract clause".
