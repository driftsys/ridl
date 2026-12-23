> **Built.** The compiler checks `.rsdl` files against this reference, lowers
> the system to the IR beside the package IR (§13), and `ridl diff` compares at
> the system (§14). No runtime reads the system artifact, and §12's reserved
> items are not built. `Node` of `ridl-loopback` reads the deployment descriptor
> written from the system and delivers between instances of one machine; no
> runtime in this workspace delivers a message between two machines. See
> [Describing a system](../rsdl.md) and
> [what is built](../introduction.md#what-is-built).

{{#include ../../specification/rsdl-language-reference.md}}
