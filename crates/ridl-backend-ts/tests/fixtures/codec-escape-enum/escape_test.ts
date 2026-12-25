// The codec over an enum named `Object`, whose class `flatc` names `Object_`.
// The recipe `_codec-ts-check` copies this file beside the generated files.

import assert from "node:assert/strict";
import * as codec from "./escape.enums.codec.ts";
import * as t from "./escape.enums.ts";

Deno.test("an enum named Object round-trips in every position", () => {
  assert.equal(codec.decodeObject(codec.encodeObject(t.Object.B)), t.Object.B);
  const holder: t.Holder = {
    one: t.Object.B,
    maybe: t.Object.A,
    list: [t.Object.B, t.Object.A],
    table: [["a" as t.Key, t.Object.B]],
  };
  assert.deepEqual(codec.decodeHolder(codec.encodeHolder(holder)), holder);
  const pick: t.Pick = { kind: "one", value: t.Object.B };
  assert.deepEqual(codec.decodePick(codec.encodePick(pick)), pick);
  const params: codec.ControlSelectParams = {
    one: t.Object.B,
    other: t.Object.A,
  };
  assert.deepEqual(
    codec.decodeControlSelectParams(codec.encodeControlSelectParams(params)),
    params,
  );
});
