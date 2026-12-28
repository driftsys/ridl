// The codec of types named like FlatBuffers scalar types: `deno check` reads
// the module against the object API that `flatc` writes, so a field that
// `flatc` binds to the scalar does not type-check, and the round trip keeps
// each value. The recipe `_codec-ts-check` copies this file beside the
// generated files.

import assert from "node:assert/strict";
import * as codec from "./keys.demo.codec.ts";
import * as t from "./keys.demo.ts";

Deno.test("types named like scalar types round-trip", () => {
  const value: t.Report = {
    level: t.int.b,
    previous: t.int.b,
    levels: [t.int.b, t.int.a],
    flag: { n: 42 },
    choice: { kind: "leaf", value: { n: 9 } },
  };
  assert.deepEqual(codec.decodeReport(codec.encodeReport(value)), value);
});
