// The codec of a single-component package with a struct named `Object`: the
// import of `Object_T` names a file under `flatc_out/`. The recipe
// `_codec-ts-check` copies this file beside the generated files.

import assert from "node:assert/strict";
import * as codec from "./solo.codec.ts";

Deno.test("a struct named Object round-trips", () => {
  assert.deepEqual(codec.decodeObject(codec.encodeObject({ n: true })), {
    n: true,
  });
});
