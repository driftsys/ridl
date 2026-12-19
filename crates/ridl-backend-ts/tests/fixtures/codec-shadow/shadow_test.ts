import assert from "node:assert/strict";
import type { Codec } from "@driftsys/ridl-runtime";
import { FakePort } from "@ridl-runtime-test/tests/fake_port.ts";
import * as codec from "./shadow.codec.ts";

Deno.test("an interface named like a parameter or a local of the client code binds and calls", async () => {
  const port = new FakePort(codec.CATALOG_HASH.slice());
  const loaded: Codec = {
    catalogHash: codec.CATALOG_HASH.slice(),
    typeId: () => 1,
    verify: () => ({ ok: true }),
  };
  const value = { value: 42 };
  port.onQuery = () => Promise.resolve(codec.encodeReading(value));
  const bound = [
    codec.portClient.bind(port, loaded),
    codec.codecClient.bind(port, loaded),
    codec.argsClient.bind(port, loaded),
    codec.rawClient.bind(port, loaded),
    codec.optsClient.bind(port, loaded),
    codec.listenerClient.bind(port, loaded),
  ];
  for (const client of bound) {
    assert.deepEqual(await client.read(), value);
    await client.report(value);
    client.onEvent(() => {});
  }
  assert.equal(codec.signalChecks(loaded).length, 6);
});
