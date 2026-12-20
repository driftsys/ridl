# A component consumes the interfaces it provides — design

Status: draft, awaiting approval. Date: 2026-12-20.

## Intent

A component is one program. One component can offer two services, `A` and `B`,
where the code behind `A` reads an interface `X` that `B` lists. That code has
to read `X` through the runtime, with the generated consumer face of `X`, as a
consumer in another component would. Two reasons:

- **A later split.** When `A` and `B` move into two components, the code behind
  `A` does not change. Only the rsdl source changes.
- **Loopback checks.** A component can read back what it publishes, for example
  to check that a signal it sets is the signal a consumer sees.

Today the generated marker type of a component gives the consumer side
(`require`, `consumer_port`) only for an interface on a `requires` line, and
RSDL-308 refuses a `requires` line that names an interface the component offers.
So the generated API gives a component no consumer side for its own interfaces.

## Goals

- A component binds the generated consumer face of every interface it provides,
  with no `requires` line.
- The rsdl language does not change. RSDL-308 stays.
- The change to generated code is additive.

## Non-goals

- A link from a component to itself in the lowered system, the deployment
  descriptor or `ridl diff`.
- A statement in the source that it is `A` that uses `X`. rsdl does not describe
  the inside of a component.
- Arbitration between several instances of one component.
- The TypeScript output.

## Anti-goal

A split that compiles while the new component has no `requires X` line. The
design keeps this a compile error: the new component does not provide `X`, so
its marker type has no consumer side for `X` until the line is added.

## Approaches

1. **Implicit (chosen).** Providing an interface gives the consumer side too.
   The generator emits `Requires<I>` beside `Provides<I>` for every provided
   interface. No language change. The dependency of `A` on `X` is not written in
   the source; on a split the Rust compiler reports the missing `requires` line.
   Every component gains the consumer side of every interface it provides.
2. **Written.** Lift RSDL-308 for a component with one instance, so that
   `component C { offers A, offers B, requires X }` is legal. An experiment with
   the rule switched off showed that this already builds, generates a
   `Role::Both` row and runs over the loopback. It is a language change, it
   lowers a link from the component to itself, and it leaves a component with
   several instances refused until arbitration exists.
3. **Two components in one program.** Declare `A` and `B` in two components and
   place both on one machine. Rejected: for the owner a component is the
   program.

The owner chose approach 1 on 2026-12-20.

## Design

### Generated code

For each interface `I` that a component provides, the `instances` module emits
`impl ridl_rt::attach::Requires<I>` for the marker type, beside the
`impl Provides<I>` it emits today. Nothing else in the module changes:

- The attach table is unchanged. The row of `I` keeps `Role::Provided`.
- The catalog of `I` is already in the table of the component, so `require` and
  `consumer_port` find it.

`Component::require::<Client<_>, _>(&source)` and `consumer_port::<I, _>` then
compile for a provided interface.

### Meaning of the traits and of the role

- `Provides<I>`: the system declares that the component provides `I`. Unchanged.
- `Requires<I>`: the component may consume `I`. It holds for an interface on a
  `requires` line and for an interface the component provides.
- `Role::Provided`: the component provides the interface and may consume it.
- `Role::Both` is produced by no valid system, as today. Whether to remove it is
  decided with pull request #1513, not here.

### Runtime

A participant that provides an interface can consume it. The grant already
allows this: a grant is per catalog, and the offering component reaches the
catalog of every interface its services list (rsdl reference §11). An experiment
over the loopback store read a component's own signal, received its own event
and served its own command.

- `ridl-loopback`: add a test of the store and a test of `Node` in which one
  instance provides an interface and consumes it through the generated marker
  type.
- `ridl-rt-conformance`: add a contract test that a port set which provides an
  interface also delivers it to a consumer port of the same participant, for a
  signal, an event and a command.

### The lowered system

Unchanged. No link, route or channel names the component as a consumer of its
own interface. A runtime that delivers only to the consumers listed in the
deployment descriptor does not deliver to such a consumer; the design record
states this limit.

### RSDL-308

The rule and its code stay. The message gains the instruction: a component may
consume the interfaces of the services it offers, so the `requires` line is
removed.

## Documents to amend

- `docs/specification/rsdl-language-reference.md` §3.2 and §11: a component may
  consume the interfaces it offers; RSDL-308 says to remove the line.
- `docs/book/generated-code.md`: the marker type implements `Requires<I>` for a
  provided interface; the sentences on which methods compile.
- `docs/design/ridl-rt.md` and ADR-0021: the meaning of `Requires` and of
  `Role::Provided`.
- `docs/design/deployment-descriptor.md`: the limit on descriptor consumers.
- Rustdoc of `ridl_rt::attach`.

## Frozen surfaces

- `generated-crate`: additive, one `impl` per provided interface. The dumps
  under `freeze/` are regenerated.
- `runtime-crates`: no signature changes. Rustdoc only.

## Left to the builder

- The names and the files of the new tests.
- The exact wording of the RSDL-308 message and of the amended sentences.

## Open

- Runtimes outside this repository have to let a participant consume what it
  provides. Not checked here.
- `Node` of `ridl-loopback` with a provider that consumes its own interface was
  read, not run. The first test of the plan runs it.
