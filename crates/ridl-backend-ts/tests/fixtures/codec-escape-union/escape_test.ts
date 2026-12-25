// The codec over a union named `Object`, whose class `flatc` names `Object_`.
// The recipe `_codec-ts-check` copies this file beside the generated files.

import assert from "node:assert/strict";
import * as codec from "./escape.unions.codec.ts";
import * as t from "./escape.unions.ts";

Deno.test("a union named Object round-trips in every position", () => {
  const value: t.Object = { kind: "class", value: { n: true } };
  assert.deepEqual(codec.decodeObject(codec.encodeObject(value)), value);
  const holder: t.Holder = {
    one: value,
    maybe: { kind: "other", value: { n: false } },
    list: [value],
  };
  assert.deepEqual(codec.decodeHolder(codec.encodeHolder(holder)), holder);
});
