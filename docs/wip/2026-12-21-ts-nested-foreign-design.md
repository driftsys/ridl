# TypeScript: a nested interface of another package — design

Issue: driftsys/ridl#1540. Follow-up of driftsys/ridl#1522.

## Intent

`ridl build --emit typescript` refuses a nested member whose interface is
declared by another package of the unit, with RIDL-168 at the member. The Rust
output accepts the same declaration. The TypeScript output should accept it too,
so that a model that splits its interfaces over packages generates for both
languages.

```text
Screen { slots : [app.parts.Widget; 2] }   // Screen is in package app
```

## Why it is refused today

A view of one nested instance is the nested interface's client class, built
under the instance's interface number by a factory `new<Nested>ClientView`. The
class's constructor is private; the factory is a module-level `let` that the
class assigns in a static block, and the module does not export it. The module
of package `app` therefore cannot make a view of `app.parts.Widget`.

## Approaches

- **A. Export the factory from every module that declares a client class.**
  Chosen by the owner (2026-12-21). No model change; one more exported name per
  client class; the output of a package does not depend on which other packages
  nest its interfaces.
- **B. Export the factory only where another package nests the interface.**
  ridlc would pass that set to the backend. Exact output, but a package's module
  changes when a consumer starts nesting one of its interfaces, and the
  backend's public function gains a parameter. Not chosen.
- **C. A factory registry in `@driftsys/ridl-runtime`, keyed by name.** No new
  export, but a runtime package change and a lookup that fails at run time
  instead of at type check. Not chosen.

## Design

1. Every codec module that declares a client class exports its factory:
   `export let new<Name>ClientView: (port, codec, iface: number) => <Name>Client;`.
   Its doc comment says it is for generated modules of other packages and is not
   part of the user API (`@internal`). The constructor stays private.
2. The module of the outer interface reaches the nested interface through the
   namespace import of the other package's codec module, `<alias>_codec`, the
   import a payload type of another package already adds. The factory, the class
   `<Nested>Client`, the type `<Nested>Event` and the member table `<Nested>`
   all come from it. `<alias>` alone is the domain module, which has none of
   them.
3. Everything the outer module already does for a nested member of its own
   package holds for one of another package: the accessor (named and indexed
   forms), the event variant and its delivery through each view, and the signal
   registration in `bind` and `signalChecks` under each instance number. The
   instance numbers come from the outer module's own member table, as today.
4. The codegen model describes a nested interface of another package by the
   number and the kind of its members only. Whether that interface has a client
   class, its signal names and its port type need its whole model. The backend
   takes it from the other packages of the build, which `RawIr::others` already
   gives it, and applies the same rules as for its own package (owner,
   2026-12-22). The codegen protocol does not change. The output of a package
   then depends on the packages it imports, never on its users.
5. One refusal stays. A package with no payload type and no stream call gets no
   codec module, so there is nothing to import. RIDL-168 remains for a nested
   interface of such a package, when the build writes codec modules, with a
   message that says so. The rest of `design_lints::nested_package_refusals` and
   of the backend's `GenerateError` goes.

## Done when

- `--emit typescript` accepts the declaration above.
- A Deno test, in the style of the existing codec fixtures under
  `crates/ridl-backend-ts/tests/fixtures/`, builds two packages where one nests
  an interface of the other with two instances, and shows that each view
  addresses the port under its own instance number (a call on instance 1 does
  not reach instance 0, and an event raised on instance 1 is delivered with
  index 1).
- RIDL-168 is drawn for a nested interface of another package only when that
  package gets no codec module.

## Non-goals

- Streams of a nested interface in TypeScript: they stay refused for
  `--emit typescript` (see the #1516 design).
- A nested member of an inline service body: still nothing in the TypeScript
  output (driftsys/ridl#1486).

## Left to the builder

- Whether a module that declares a client class nobody nests still exports the
  factory: yes, always (approach A).
