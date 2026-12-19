// An `internal` interface that nests a public one still has a table, and its
// nested entry names the table of the nested interface. The module has to
// parse, declare `Widget` before `Screen`, and give `Screen` to `connect` as an
// `InterfaceTable` of the transport package. The recipe `_codec-ts-check`
// copies this file beside the generated files.

import assert from "node:assert/strict";
import type { InterfaceTable } from "@driftsys/ridl-transport-ws";
import type { Codec } from "@driftsys/ridl-runtime";
import * as codec from "./nested.hidden.codec.ts";

Deno.test("the table of an internal interface names the table it nests", () => {
  const tables: readonly InterfaceTable[] = [codec.Screen, codec.Widget];
  assert.equal(tables.length, 2);
  assert.equal(codec.Screen.slot.table, codec.Widget);
  assert.equal(codec.Screen.slot.kind, "nested");
});

Deno.test("signalChecks covers the signal of each instance of an internal outer interface", () => {
  const loaded: Codec = {
    catalogHash: codec.CATALOG_HASH.slice(),
    typeId: () => 1,
    verify: () => ({ ok: true }),
  };
  const pairs = codec.signalChecks(loaded).map((entry) =>
    `${entry.iface}/${entry.ord}`
  );
  // `Widget` is interface 3 with its signal on ordinal 1, and its one instance
  // under `Screen.slot` is interface 2.
  assert.deepEqual(pairs.sort(), ["2/1", "3/1"]);
});
