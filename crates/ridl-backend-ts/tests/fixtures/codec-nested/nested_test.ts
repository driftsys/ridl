// The views of the nested interface members that the codec module writes for
// the interfaces `Screen` and `Rack`, over the in-process fake port of the
// runtime package and a scripted codec. The instance numbers are the numbers of
// the fixture's `interfaces.lock`, which are not in index order: the instances
// of `Screen.slots` are 12, 11, 10 and 14. The recipe `_codec-ts-check` copies
// this file beside the generated files. It also checks that the generated tables
// of interfaces that nest others are assignable to the `InterfaceTable` type of
// `@driftsys/ridl-transport-ws`.

import assert from "node:assert/strict";
import {
  type Caller,
  type Codec,
  type EventSource,
  type RawOccurrence,
  type RawSample,
  type SignalReader,
} from "@driftsys/ridl-runtime";
import type { InterfaceTable } from "@driftsys/ridl-transport-ws";
import { FakePort } from "@ridl-runtime-test/tests/fake_port.ts";
import * as codec from "./nested.demo.codec.ts";
import type * as t from "./nested.demo.ts";

const SLOTS = [12, 11, 10, 14];
const SLOT0 = 9;
const GAUGE = 7;
const REAR_SLOTS = [4, 5];

const level = (value: number) => value as t.Level;
const envelope = { stamp: 3n, seq: 4n };

/** A codec that accepts every payload and counts the reads of its hash. */
function scripted() {
  const ids = new Map<string, number>();
  const reads = { catalogHash: 0 };
  const loaded: Codec = {
    get catalogHash() {
      reads.catalogHash += 1;
      return codec.CATALOG_HASH.slice();
    },
    typeId(name) {
      if (!ids.has(name)) ids.set(name, ids.size + 1);
      return ids.get(name)!;
    },
    verify: () => ({ ok: true }),
  };
  return { loaded, reads };
}

const port = () => new FakePort(codec.CATALOG_HASH.slice());
/** The calls of a client, without the checks that `bind` registers. */
const sent = (fake: FakePort) =>
  fake.calls.filter((call) => call.method !== "checkWith");
/** The `iface/ord` of each check that `bind` registered, in order. */
const registered = (fake: FakePort) =>
  fake.calls
    .filter((call) => call.method === "checkWith")
    .map((call) => `${call.iface}/${call.ord}`);

const live = (payload: Uint8Array): RawSample => ({
  provenance: "live",
  envelope,
  payload,
  lastGood: payload,
});

const occurrence = (
  iface: number,
  ord: number,
  payload: Uint8Array,
): RawOccurrence => ({ iface, ord, envelope, payload });

const moved = (iface: number, a: number, b: number) =>
  occurrence(
    iface,
    codec.Widget.moved.ord,
    codec.Widget.moved.payload.encode({ a: level(a), b: level(b) }),
  );

const dimmed = (value: number) =>
  occurrence(
    codec.Screen.iface,
    codec.Screen.dimmed.ord,
    codec.Screen.dimmed.payload.encode(level(value)),
  );

/** A port whose stream calls stay open until the test ends each one. */
function streaming() {
  const fake = port();
  const replies: ReadableStreamDefaultController<Uint8Array>[] = [];
  const uploads: Uint8Array[][] = [];
  const answers: ((bytes: Uint8Array) => void)[] = [];
  const upload = () => {
    const chunks: Uint8Array[] = [];
    uploads.push(chunks);
    return new WritableStream<Uint8Array>({
      write(bytes) {
        chunks.push(bytes.slice());
      },
    });
  };
  fake.queryStream = (iface, ord, args, opts) => {
    fake.calls.push({ method: "queryStream", iface, ord, args, opts });
    return new ReadableStream({
      start(controller) {
        replies.push(controller);
      },
    });
  };
  fake.commandStream = (iface, ord, args, opts) => {
    fake.calls.push({ method: "commandStream", iface, ord, args, opts });
    return { upload: upload(), accepted: Promise.resolve() };
  };
  fake.queryWithUpload = (iface, ord, args, opts) => {
    fake.calls.push({ method: "queryWithUpload", iface, ord, args, opts });
    const reply = Promise.withResolvers<Uint8Array>();
    answers.push(reply.resolve);
    return { upload: upload(), reply: reply.promise };
  };
  const made = () =>
    sent(fake).map((call) => [call.method, call.iface, call.ord]);
  return { fake, replies, uploads, answers, made };
}

Deno.test("the table holds the instance numbers of the lock, not in index order", () => {
  assert.deepEqual(codec.Screen.slots.instances, SLOTS);
  assert.deepEqual(codec.Screen.slot0.instances, [SLOT0]);
  assert.deepEqual(codec.Rack.rearSlots.instances, REAR_SLOTS);
});

Deno.test("a call, a query and a subscription of an indexed view address its instance number", async () => {
  const fake = port();
  const client = codec.ScreenClient.bind(fake, scripted().loaded);
  fake.onQuery = () =>
    Promise.resolve(
      codec.Widget.read.reply.encode({ a: level(1), b: level(2) }),
    );
  const view = client.slots(2)!;
  await view.setLevel(level(5));
  assert.deepEqual(await view.read(level(7)), { a: level(1), b: level(2) });
  await view.subscribeLevel();
  await view.subscribeMoved();
  assert.deepEqual(
    sent(fake).map((call) => [call.method, call.iface, call.ord]),
    [
      ["command", 10, codec.Widget.setLevel.ord],
      ["query", 10, codec.Widget.read.ord],
      ["subscribe", 10, codec.Widget.level.ord],
      ["subscribe", 10, codec.Widget.moved.ord],
    ],
  );
  // Each index reaches its own number, in lock order.
  for (const [index, number] of SLOTS.entries()) {
    await client.slots(index)!.setLevel(level(1));
    assert.equal(sent(fake).at(-1)!.iface, number);
  }
});

Deno.test("a held sample, a read and a watch of an indexed view use its instance number", async () => {
  const fake = port();
  const client = codec.ScreenClient.bind(fake, scripted().loaded);
  const view = client.slots(2)!;
  const payload = codec.Widget.level.payload.encode(level(40));
  // A publish under another instance, and under the outer number, is not seen.
  fake.publish(
    11,
    codec.Widget.level.ord,
    live(codec.Widget.level.payload.encode(level(1))),
  );
  fake.publish(
    codec.Screen.iface,
    codec.Widget.level.ord,
    live(codec.Widget.level.payload.encode(level(2))),
  );
  assert.equal(view.level().provenance, "init");
  const seen: number[] = [];
  const stop = view.watchLevel((sample) => seen.push(sample.value));
  const pending = view.readLevel();
  fake.publish(10, codec.Widget.level.ord, live(payload));
  assert.equal((await pending).value, level(40));
  assert.equal(view.level().value, level(40));
  assert.deepEqual(seen, [level(40)]);
  stop();
  assert.equal(fake.watcherCount(10, codec.Widget.level.ord), 0);
});

Deno.test("the view of a named member addresses the number of the named instance", async () => {
  const fake = port();
  const client = codec.ScreenClient.bind(fake, scripted().loaded);
  const view = client.slot0();
  await view.setLevel(level(5));
  await view.subscribeLevel();
  fake.publish(
    SLOT0,
    codec.Widget.level.ord,
    live(codec.Widget.level.payload.encode(level(9))),
  );
  assert.equal(view.level().value, level(9));
  assert.deepEqual(
    sent(fake).map((call) => [call.method, call.iface]),
    [["command", SLOT0], ["subscribe", SLOT0]],
  );
  const gauge = client.gauge();
  fake.publish(
    GAUGE,
    codec.Gauge.value.ord,
    live(codec.Gauge.value.payload.encode(level(3))),
  );
  assert.equal(gauge.value().value, level(3));
});

Deno.test("an index that is not an instance gives undefined, and the count is the declared one", () => {
  const client = codec.ScreenClient.bind(port(), scripted().loaded);
  assert.equal(codec.ScreenClient.SLOTS, 4);
  assert.equal(codec.ScreenClient.SLOTS, SLOTS.length);
  assert.ok(client.slots(0) !== undefined);
  assert.ok(client.slots(codec.ScreenClient.SLOTS - 1) !== undefined);
  for (const index of [codec.ScreenClient.SLOTS, -1, 1.5, NaN]) {
    assert.equal(client.slots(index), undefined, `index ${index}`);
  }
  assert.equal(codec.RackClient.REAR_SLOTS, 2);
});

Deno.test("the accessor returns the same view each time", () => {
  const client = codec.ScreenClient.bind(port(), scripted().loaded);
  assert.equal(client.slots(1), client.slots(1));
  assert.notEqual(client.slots(0), client.slots(1));
  assert.equal(client.slot0(), client.slot0());
});

Deno.test("a fixed-only nested interface gets no client class and no accessor", () => {
  const client = codec.ScreenClient.bind(port(), scripted().loaded);
  assert.equal((client as unknown as Record<string, unknown>).plate, undefined);
  assert.equal((codec as Record<string, unknown>).PlateClient, undefined);
  assert.equal(codec.Screen.plate.kind, "nested");
});

Deno.test("bind registers each nested signal under each instance number and the own signal under the outer number", () => {
  const fake = port();
  const { loaded, reads } = scripted();
  codec.ScreenClient.bind(fake, loaded);
  const level = codec.Widget.level.ord;
  assert.deepEqual(registered(fake), [
    `6/${codec.Screen.brightness.ord}`,
    ...[...SLOTS, SLOT0].map((number) => `${number}/${level}`),
    `${GAUGE}/${codec.Gauge.value.ord}`,
  ]);
  // The catalog is checked once, for the outer client and not for each view.
  assert.equal(reads.catalogHash, 1);
  assert.deepEqual(
    fake.calls.filter((call) => call.method === "checkWith").length,
    7,
  );
});

Deno.test("an interface that nests only registers the checks of its instances", () => {
  const fake = port();
  const client = codec.RackClient.bind(fake, scripted().loaded);
  assert.deepEqual(
    registered(fake),
    REAR_SLOTS.map((number) => `${number}/${codec.Widget.level.ord}`),
  );
  assert.equal(client.rearSlots(2), undefined);
  void client.rearSlots(1)!.subscribeLevel();
  assert.equal(sent(fake)[0].iface, 5);
});

Deno.test("signalChecks holds one entry per instance for each nested signal", () => {
  const entries = codec.signalChecks(scripted().loaded);
  assert.deepEqual(
    entries.map((entry) => `${entry.iface}/${entry.ord}`),
    [
      `${codec.Widget.iface}/1`,
      `${codec.Gauge.iface}/1`,
      `${codec.Screen.iface}/1`,
      ...[...SLOTS, SLOT0].map((number) => `${number}/1`),
      `${GAUGE}/1`,
      ...REAR_SLOTS.map((number) => `${number}/1`),
    ],
  );
});

Deno.test("a top-level client of a nested interface still addresses its own number", async () => {
  const fake = port();
  const client = codec.WidgetClient.bind(fake, scripted().loaded);
  await client.setLevel(level(1));
  await client.subscribeLevel();
  assert.deepEqual(registered(fake), [
    `${codec.Widget.iface}/${codec.Widget.level.ord}`,
  ]);
  assert.deepEqual(
    sent(fake).map((call) => call.iface),
    [codec.Widget.iface, codec.Widget.iface],
  );
});

Deno.test("the outer onEvent delivers an own event, an indexed instance event and a named instance event", () => {
  const fake = port();
  const client = codec.ScreenClient.bind(fake, scripted().loaded);
  const seen: codec.ScreenEvent[] = [];
  client.onEvent((event) => seen.push(event));
  fake.occur(dimmed(30));
  fake.occur(moved(10, 1, 2));
  fake.occur(moved(12, 3, 4));
  fake.occur(moved(14, 5, 6));
  fake.occur(moved(SLOT0, 7, 8));
  const pair = (iface: number, a: number, b: number) => ({
    event: "moved" as const,
    occurrence: {
      iface,
      ord: codec.Widget.moved.ord,
      envelope,
      value: { a: level(a), b: level(b) },
    },
  });
  assert.deepEqual(seen, [
    {
      event: "dimmed",
      occurrence: {
        iface: 6,
        ord: codec.Screen.dimmed.ord,
        envelope,
        value: level(30),
      },
    },
    { event: "slots", index: 2, inner: pair(10, 1, 2) },
    { event: "slots", index: 0, inner: pair(12, 3, 4) },
    { event: "slots", index: 3, inner: pair(14, 5, 6) },
    { event: "slot0", inner: pair(SLOT0, 7, 8) },
  ]);
});

Deno.test("an instance event and an own event of the same ordinal reach the right handler", () => {
  assert.equal(codec.Screen.dimmed.ord, codec.Widget.moved.ord);
  const fake = port();
  const client = codec.ScreenClient.bind(fake, scripted().loaded);
  const outer: codec.ScreenEvent[] = [];
  const own: string[] = [];
  client.onEvent((event) => outer.push(event));
  const view = client.slots(1)!;
  view.onEvent((event) => own.push(event.event));
  fake.occur(dimmed(1));
  assert.deepEqual(outer.map((event) => event.event), ["dimmed"]);
  assert.deepEqual(own, []);
  fake.occur(moved(11, 1, 2));
  assert.deepEqual(outer.map((event) => event.event), ["dimmed", "slots"]);
  assert.deepEqual(own, ["moved"]);
  // The same ordinal under an instance that the view does not hold is not its event.
  fake.occur(moved(12, 1, 2));
  assert.deepEqual(own, ["moved"]);
});

Deno.test("the function that onEvent returns removes every listener", () => {
  const fake = port();
  const client = codec.ScreenClient.bind(fake, scripted().loaded);
  const seen: codec.ScreenEvent[] = [];
  const stop = client.onEvent((event) => seen.push(event));
  fake.occur(dimmed(1));
  fake.occur(moved(11, 1, 2));
  fake.occur(moved(SLOT0, 1, 2));
  assert.equal(seen.length, 3);
  stop();
  fake.occur(dimmed(2));
  for (const number of [...SLOTS, SLOT0]) fake.occur(moved(number, 1, 2));
  assert.equal(seen.length, 3);
});

Deno.test("the onEvent of a view delivers the events of its instance only", () => {
  const fake = port();
  const client = codec.ScreenClient.bind(fake, scripted().loaded);
  const seen: codec.WidgetEvent[] = [];
  const stop = client.slots(3)!.onEvent((event) => seen.push(event));
  fake.occur(moved(10, 1, 2));
  fake.occur(moved(14, 5, 6));
  assert.deepEqual(seen, [{
    event: "moved",
    occurrence: {
      iface: 14,
      ord: codec.Widget.moved.ord,
      envelope,
      value: { a: level(5), b: level(6) },
    },
  }]);
  stop();
  fake.occur(moved(14, 5, 6));
  assert.equal(seen.length, 1);
});

Deno.test("the generated tables of interfaces that nest others are interface tables of the transport package", () => {
  // Each assignment is checked by `deno check` against the real type.
  const tables: readonly InterfaceTable[] = [
    codec.Screen,
    codec.Rack,
    codec.Widget,
    codec.Gauge,
    codec.Plate,
  ];
  assert.equal(tables.length, 5);
  assert.equal(codec.Screen.slots.table, codec.Widget);
  assert.equal(codec.Screen.plate.table, codec.Plate);
  assert.equal(codec.Rack.rearSlots.table, codec.Widget);
});

Deno.test("a stream query of two instances at once reads each instance under its own number", async () => {
  const { fake, replies, made } = streaming();
  const client = codec.ScreenClient.bind(fake, scripted().loaded);
  const first = Array.fromAsync(client.slots(0)!.chunks(level(1)));
  const second = Array.fromAsync(client.slots(2)!.chunks(level(2)));
  assert.deepEqual(made(), [
    ["queryStream", SLOTS[0], codec.Widget.chunks.ord],
    ["queryStream", SLOTS[2], codec.Widget.chunks.ord],
  ]);
  const element = codec.Widget.chunks.streams[0].element;
  const pair = (value: number) => ({ a: level(value), b: level(value) });
  replies[1].enqueue(element.encode(pair(20)));
  replies[0].enqueue(element.encode(pair(10)));
  replies[1].enqueue(element.encode(pair(21)));
  replies[0].close();
  replies[1].close();
  assert.deepEqual(await first, [pair(10)]);
  assert.deepEqual(await second, [pair(20), pair(21)]);
});

Deno.test("a stream query of text of two instances at once reads each instance under its own number", async () => {
  const { fake, replies, made } = streaming();
  const client = codec.ScreenClient.bind(fake, scripted().loaded);
  const first = Array.fromAsync(client.slots(0)!.lines());
  const second = Array.fromAsync(client.slots(2)!.lines());
  assert.deepEqual(made(), [
    ["queryStream", SLOTS[0], codec.Widget.lines.ord],
    ["queryStream", SLOTS[2], codec.Widget.lines.ord],
  ]);
  const text = new TextEncoder();
  replies[1].enqueue(text.encode("second"));
  replies[0].enqueue(text.encode("first"));
  replies[0].close();
  replies[1].close();
  assert.equal((await first).join(""), "first");
  assert.equal((await second).join(""), "second");
});

Deno.test("an upload of bytes of two instances at once reaches its own instance", async () => {
  const { fake, uploads, made } = streaming();
  const client = codec.ScreenClient.bind(fake, scripted().loaded);
  const first = client.slots(0)!.put();
  const second = client.slots(2)!.put();
  assert.deepEqual(made(), [
    ["commandStream", SLOTS[0], codec.Widget.put.ord],
    ["commandStream", SLOTS[2], codec.Widget.put.ord],
  ]);
  const one = first.upload.getWriter();
  const two = second.upload.getWriter();
  await two.write(Uint8Array.of(2));
  await one.write(Uint8Array.of(1));
  await one.close();
  await two.close();
  await Promise.all([first.accepted, second.accepted]);
  assert.deepEqual(uploads, [[Uint8Array.of(1)], [Uint8Array.of(2)]]);
});

Deno.test("an upload with a reply of two instances at once reaches its own instance", async () => {
  const { fake, uploads, answers, made } = streaming();
  const client = codec.ScreenClient.bind(fake, scripted().loaded);
  const first = client.slots(0)!.send();
  const second = client.slots(2)!.send();
  assert.deepEqual(made(), [
    ["queryWithUpload", SLOTS[0], codec.Widget.send.ord],
    ["queryWithUpload", SLOTS[2], codec.Widget.send.ord],
  ]);
  const one = first.upload.getWriter();
  const two = second.upload.getWriter();
  const pair = (value: number) => ({ a: level(value), b: level(value) });
  await two.write(pair(2));
  await one.write(pair(1));
  await one.close();
  await two.close();
  const element = codec.Widget.send.streams[0].element;
  assert.deepEqual(uploads.map((chunks) => chunks.map(element.decode)), [
    [pair(1)],
    [pair(2)],
  ]);
  answers[1](codec.Widget.send.reply.encode(level(20)));
  answers[0](codec.Widget.send.reply.encode(level(10)));
  assert.equal(await first.reply, level(10));
  assert.equal(await second.reply, level(20));
});

Deno.test("bind of the outer class refuses a port without StreamCaller", () => {
  const plain: Caller & SignalReader & EventSource = port();
  // A type check only, so the closure is not called. `Screen` has no call of
  // its own: the need comes from the views of its nested members.
  const _bind = () =>
    // @ts-expect-error: a nested stream member needs a `StreamCaller`
    codec.ScreenClient.bind(plain, scripted().loaded);
});
