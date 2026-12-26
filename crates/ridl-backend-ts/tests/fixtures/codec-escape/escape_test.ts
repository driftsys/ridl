// The codec over declarations that `flatc`'s TypeScript output renames with a
// trailing `_`: enum values and union arms named after a keyword, and a struct
// named `Object`. Also over field names that end in `_` or hold `__`. The
// recipe `_codec-ts-check` copies this file beside the generated files.

import assert from "node:assert/strict";
import * as codec from "./escape.demo.codec.ts";
import * as t from "./escape.demo.ts";

const leaf: t.Leaf = { n: true };

/** Every member name of the numeric enum `Word`. */
const words = Object.keys(t.Word).filter((key) =>
  globalThis.Number.isNaN(globalThis.Number(key))
) as (keyof typeof t.Word)[];

const holder = (): t.Holder => ({
  one: t.Word.class,
  mode: t.Mode.yield,
  maybe: t.Mode.class,
  list: [t.Word.new, t.Word.null],
  table: [["a" as t.Key, t.Word.yield]],
  loose: t.Loose.yield,
  bits: 3 as t.Bits,
  arms: { kind: "class", value: leaf },
  cased: { kind: "Class", value: leaf },
  object: { n: true },
  objects: [{ n: false }],
  maybeObject: { n: true },
  only: t.OnlyObject.Object,
});

Deno.test("every keyword value of an enum round-trips", () => {
  assert.equal(words.length, 34);
  for (const word of words) {
    const value = t.Word[word];
    assert.equal(codec.decodeWord(codec.encodeWord(value)), value, word);
  }
  assert.equal(codec.decodeMode(codec.encodeMode(t.Mode.class)), t.Mode.class);
  assert.equal(
    codec.decodeLoose(codec.encodeLoose(t.Loose.yield)),
    t.Loose.yield,
  );
});

Deno.test("every keyword arm of a union round-trips", () => {
  for (const word of words) {
    const value = { kind: word, value: leaf } as t.Arms;
    assert.deepEqual(codec.decodeArms(codec.encodeArms(value)), value, word);
  }
  for (const kind of ["Class", "Object"] as const) {
    const value: t.Cased = { kind, value: leaf };
    assert.deepEqual(codec.decodeCased(codec.encodeCased(value)), value);
  }
});

Deno.test("a struct named Object and keyword values round-trip in every position", () => {
  assert.deepEqual(codec.decodeHolder(codec.encodeHolder(holder())), holder());
  assert.deepEqual(
    codec.decodeObject(codec.encodeObject({ n: true })),
    { n: true },
  );
  for (
    const pick of [
      { kind: "mode", value: t.Mode.class },
      { kind: "object", value: { n: true } },
    ] as t.Pick[]
  ) {
    assert.deepEqual(codec.decodePick(codec.encodePick(pick)), pick);
  }
  const params: codec.ControlSelectParams = {
    word: t.Word.yield,
    mode: t.Mode.class,
    object: { n: true },
  };
  assert.deepEqual(
    codec.decodeControlSelectParams(codec.encodeControlSelectParams(params)),
    params,
  );
});

Deno.test("fields whose names end in _ or hold __ round-trip", () => {
  const value: t.Underscored = {
    eval_: true,
    a__b: false,
    a___b: true,
    x__: false,
    x___: true,
    a_b_: false,
    a__1: true,
    new_: false,
    class__: true,
    maybe_: true,
    leaf__: { n: true },
    words_: [t.Word.class],
  };
  assert.deepEqual(
    codec.decodeUnderscored(codec.encodeUnderscored(value)),
    value,
  );
});
