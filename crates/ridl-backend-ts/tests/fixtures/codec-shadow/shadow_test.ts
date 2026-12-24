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
    codec.clientClient.bind(port, loaded),
    codec.entryClient.bind(port, loaded),
  ];
  const tables = [
    codec.port,
    codec.codec,
    codec.args,
    codec.raw,
    codec.opts,
    codec.listener,
    codec.client,
    codec.entry,
  ];
  bound.forEach((client, at) => {
    const table = tables[at];
    assert.equal(client.level().provenance, "init");
    // The decode path reads the table through its capture.
    const bytes = codec.encodeReading(value);
    port.publish(table.iface, table.level.ord, {
      provenance: "live",
      envelope: { stamp: 1n, seq: 1n },
      payload: bytes,
      lastGood: bytes,
    });
    assert.equal(client.level().provenance, "live");
    assert.deepEqual(client.level().value, value);
    const seen: unknown[] = [];
    const stop = client.onEvent((event) => seen.push(event));
    port.occur({
      iface: table.iface,
      ord: table.changed.ord,
      envelope: { stamp: 1n, seq: 1n },
      payload: codec.encodeReading(value),
    });
    stop();
    assert.equal(seen.length, 1);
  });
  for (const client of bound) {
    assert.deepEqual(await client.read(), value);
    await client.report(value);
    await client.subscribeLevel();
    client.onEvent(() => {});
  }
  assert.equal(codec.signalChecks(loaded).length, 8);
});
