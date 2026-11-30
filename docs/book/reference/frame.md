> **Specified, and built in part.** The frame below is what a runtime and a
> transport binding are written from. Its WebSocket binding (§11.1, below) is
> built: `ridl-transport-ws` speaks this frame over WebSocket as the providing
> side of a session, and the As-built note below says which rules it applies. On
> Android a runtime binds the ports over its own binder contract, outside this
> repository (§11.2, which reverses an earlier AIDL binding). The one runtime in
> this repository, `ridl-loopback`, runs in process and speaks no frame, and
> neither it nor the transport enforces a timing rule or a contract clause on
> the provider side. Producer-side signal coalescing, refresh, strict periodic
> ticks, event throttling, an event queue cap and a drop of queued events past
> their TTL are available opt-in through `ridl-rt-timed`, a wrapper over a port
> (and a consumer over one) that no runtime applies by itself, so every other
> statement below about timing enforcement and provider-side enforcement
> describes the specification and not a shipped behaviour.

{{#include ../../specification/frame-specification.md}}
