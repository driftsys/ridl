# A component requires an interface it offers — design

Status: draft, awaiting approval. Date: 2026-12-20.

## Intent

A component is one program. One component can offer two services, `A` and `B`,
where the code behind `A` reads an interface `X` that `B` lists. That code has
to read `X` through the runtime, with the generated consumer face of `X`, as a
consumer in another component would. Two reasons:

- **A later split.** When `A` and `B` move into two components, the code behind
  `A` does not change. In the rsdl source the `requires X` line moves with `A`.
- **Loopback checks.** A component can read back what it publishes, for example
  to check that a signal it sets is the signal a consumer sees.

Today RSDL-308 refuses a `requires` line that names an interface the component
offers, and the generated marker type of a component gives the consumer side
only for an interface on a `requires` line. So a component has no consumer side
for its own interfaces.

## Goals

- `component C { offers A, offers B, requires X }` is legal when `C` has one
  instance, where `X` is an interface that `A` or `B` lists.
- The dependency is in the source, in the lowered system and in the deployment
  descriptor, and it passes the checks that every other link passes.
- The generated marker type of `C` binds the provider face and the consumer face
  of `X`.

## Non-goals

- A component with more than one instance. It stays refused until the runtime
  has arbitration (rsdl reference §12).
- A statement in the source that it is `A` that uses `X`. A `requires` line
  belongs to the component, and rsdl does not describe the inside of one.
- A component that offers an interface which another component also offers.
  RSDL-502 and RSDL-408 are unchanged.
- The TypeScript output.

## Anti-goal

A dependency that no tool can see. The design does not give a component the
consumer side of an interface unless a `requires` line names it.

## Approaches

1. **Written (chosen).** Narrow RSDL-308 to a component with more than one
   instance. The line is in the source, and the link goes through the normal
   lowering and checks. On a split the line moves with `A`.
2. **Implicit.** Keep RSDL-308 and give every component the consumer side of
   every interface it provides. It saves one line of rsdl per interface. It
   leaves the dependency out of the source, the lowered system and the
   descriptor; a runtime that delivers only to the consumers the descriptor
   lists does not deliver; the checks that run per link skip it; and with
   several instances an instance receives what the other instances publish, with
   no diagnostic. Neither approach has a gain in run time or in generated code
   over the other.
3. **Two components in one program.** Declare `A` and `B` in two components and
   place both on one machine. Rejected: for the owner a component is the
   program.

The owner chose approach 1 on 2026-12-20.

## Evidence

An experiment on `main` at `b6a87592a`, with the RSDL-308 check switched off and
no other change:

- `ridl check` and `ridl build --emit rust --emit ir-text --emit deployment`
  succeed for the component above with one instance, and the generated crate
  compiles.
- The attach table of `C` holds `InterfaceUse::of::<X>(Role::Both)`, and `C`
  implements `Requires<X>` and `Provides<X>`.
- The lowered deployment holds one link, consumer `C/Unit@M`, producer
  `C/Unit@M`, crossing `same machine`.
- Over the store of `ridl-loopback`, a program that binds `C::provide` and
  `C::require` reads its own signal, receives its own event and serves its own
  command.
- With two instances, the lowering gives a link from every instance to every
  instance, and RSDL-409 is the only diagnostic.

## Design

### The rule

RSDL-308 is narrowed:

- A component with one instance may require an interface listed by a service it
  offers. One instance is the unit instance or an `instances` list of one name.
- A component with more than one instance that does so draws RSDL-308, as today.
  The message says that the runtime has no arbitration between the instances
  yet.

The line resolves by the rules of §8 with no special case: the owning service is
the service the component offers, and the offering component is the component
itself.

### The lowered system

No change to the lowering. The component has one instance, so each deployment
holds one link from the instance to itself. Its crossing kind is always
`same machine`. The grant of the component is unchanged, because it already
reaches the catalog of every interface it offers (§11). A link inside one
distribution draws no dependency between distributions. The event depth checks
(RSDL-805, RSDL-806) and the encoding check (RSDL-807) run on the link as on any
other.

### Generated Rust

No change to the generator. The row of `X` has `Role::Both`, and the marker type
implements `Provides<X>` and `Requires<X>`, so `provide`, `producer_port`,
`require` and `consumer_port` compile for `X`.

`Role::Both` now has a valid producer, so it stays in `ridl-rt`. Pull request
#1513 keeps the variant and drops the refusal it adds in the Rust backend.

### Runtime

A participant that provides an interface receives its own signals and events on
a consumer port of that interface, and a command it sends is served by its own
provider.

- `ridl-loopback`: one test over the store and one over `Node`, each with one
  instance that provides and consumes an interface through the generated marker
  type.
- `ridl-rt-conformance`: one contract test of the same rule for a signal, an
  event and a command, so that a runtime outside this repository is held to it.

## Tests

- `ridl-sem`: the one-instance case draws no diagnostic and resolves to the
  component itself; the case with two instances draws RSDL-308. The existing
  test `a_requires_line_resolves_to_one_service_and_one_offerer` changes
  accordingly.
- The diagnostics showcase corpus (`rsdl-diag-showcase`) keeps one RSDL-308: its
  `Echo` component gets two instances.
- `ridlc`: one build of the one-instance case checks the `Role::Both` row, the
  two `impl`s, and the link in the system artifact and in the deployment
  descriptor. No test builds such a link through the whole pipeline today.
- `ridl diff`: one test that adding and removing the line gives the verdict a
  `requires` line on another component's interface gives.

## Documents to amend

- `docs/specification/rsdl-language-reference.md`: §3.2 (the rule), §12 (what
  reopens with arbitration is now the case of several instances) and the
  RSDL-308 row of §16.1.
- The rsdl chapter of the book: one example of the component, and what changes
  on a split.
- `docs/book/generated-code.md`: `Role::Both` is produced by a component that
  requires an interface it offers.
- Rustdoc of `ridl_rt::attach::Role::Both`.

## Frozen surfaces

No signature changes in `runtime-crates`. The generated crate of an existing
system is unchanged, byte for byte. A new conformance test is an addition to
`ridl-rt-conformance`.

## Left to the builder

- The names and the files of the new tests.
- The exact wording of the RSDL-308 message and of the amended sentences.
- Whether the book example is a compiled fence or a fragment; the book holds one
  `system` fence.

## Open

- `Node` of `ridl-loopback`, `ridl diff`, `ridl-rt-timed` and the TypeScript
  backend were read, not run, on a link from a component to itself. The plan's
  tests run the first two.
- A runtime outside this repository has to deliver to a participant what that
  participant provides. Not checked here.
