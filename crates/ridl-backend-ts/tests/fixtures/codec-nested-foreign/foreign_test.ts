// The views of the nested interface members of `Screen`, whose interfaces
// `Widget` and `Pipe` other packages of the unit declare, over the in-process
// fake port of the runtime package and a scripted codec: among them the stream
// calls and uploads of two instances at once, and the `StreamCaller` port that
// `bind` asks for. The instance numbers are the numbers of the fixture's
// `interfaces.lock`: the instances of `Screen.slots` are 2 and 3, and
// `Screen.pipe` is 5. It also runs `RackClient`, the client of the service
// `Rack` of the package `demo.rack`, which has an inline body: `Rack` is 7,
// its nested member `knob` is 8 and `widget` is 9. The recipe
// `_codec-ts-check` copies this file beside the generated files.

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
import * as codec from "./demo.codec.ts";
import * as parts from "./demo.parts.codec.ts";
import * as pipes from "./demo.pipes.codec.ts";
import * as rack from "./demo.rack.codec.ts";
import type * as r from "./demo.rack.ts";
import type * as t from "./demo.parts.ts";

const SLOTS = [2, 3];
const PIPE = 5;

const level = (value: number) => value as t.Level;
const envelope = { stamp: 3n, seq: 4n };

/** A codec that accepts every payload. */
function scripted(): Codec {
  const ids = new Map<string, number>();
  return {
    get catalogHash() {
      return codec.CATALOG_HASH.slice();
    },
    typeId(name) {
      if (!ids.has(name)) ids.set(name, ids.size + 1);
      return ids.get(name)!;
    },
    verify: () => ({ ok: true }),
  };
}

const port = () => new FakePort(codec.CATALOG_HASH.slice());
/** The calls of a client, without the checks that `bind` registers. */
const sent = (fake: FakePort) =>
  fake.calls.filter((call) => call.method !== "checkWith");

const live = (payload: Uint8Array): RawSample => ({
  provenance: "live",
  envelope,
  payload,
  lastGood: payload,
});

const moved = (iface: number, value: number): RawOccurrence => ({
  iface,
  ord: parts.Widget.moved.ord,
  envelope,
  payload: parts.Widget.moved.payload.encode(level(value)),
});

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

Deno.test("the table of the outer interface names the table of the other package", () => {
  assert.deepEqual(codec.Screen.slots.instances, SLOTS);
  assert.equal(codec.Screen.slots.table, parts.Widget);
  const tables: readonly InterfaceTable[] = [codec.Screen, parts.Widget];
  assert.equal(tables.length, 2);
});

Deno.test("a command on an indexed view reaches the number of its instance only", async () => {
  const fake = port();
  const client = codec.ScreenClient.bind(fake, scripted());
  await client.slots(1)!.setLevel(level(5));
  assert.deepEqual(
    sent(fake).map((call) => [call.method, call.iface, call.ord]),
    [["command", 3, parts.Widget.setLevel.ord]],
  );
  assert.equal(sent(fake).filter((call) => call.iface === 2).length, 0);
  assert.equal(client.slots(2), undefined);
});

Deno.test("an event under the number of an instance arrives with its index and the event type of the other package", () => {
  const fake = port();
  const client = codec.ScreenClient.bind(fake, scripted());
  const seen: codec.ScreenEvent[] = [];
  client.onEvent((event) => seen.push(event));
  fake.occur(moved(3, 40));
  fake.occur(moved(2, 41));
  const inner = (iface: number, value: number): parts.WidgetEvent => ({
    event: "moved",
    occurrence: {
      iface,
      ord: parts.Widget.moved.ord,
      envelope,
      value: level(value),
    },
  });
  assert.deepEqual(seen, [
    { event: "slots", index: 1, inner: inner(3, 40) },
    { event: "slots", index: 0, inner: inner(2, 41) },
  ]);
});

Deno.test("signalChecks has one entry per instance, and a sample of an instance is decoded", async () => {
  const entries = codec.signalChecks(scripted());
  const own = entries.filter((entry) => SLOTS.includes(entry.iface));
  assert.deepEqual(
    own.map((entry) => `${entry.iface}/${entry.ord}`),
    SLOTS.map((number) => `${number}/${parts.Widget.level.ord}`),
  );
  const fake = port();
  const client = codec.ScreenClient.bind(fake, scripted());
  const view = client.slots(1)!;
  await view.subscribeLevel();
  fake.publish(
    3,
    parts.Widget.level.ord,
    live(parts.Widget.level.payload.encode(level(40))),
  );
  assert.equal(view.level().value, level(40));
  assert.equal(client.slots(0)!.level().provenance, "init");
});

Deno.test("a stream query of two instances at once reads each instance under its own number", async () => {
  const { fake, replies, made } = streaming();
  const client = codec.ScreenClient.bind(fake, scripted());
  const first = Array.fromAsync(client.slots(0)!.chunks(level(1)));
  const second = Array.fromAsync(client.slots(1)!.chunks(level(2)));
  assert.deepEqual(made(), [
    ["queryStream", SLOTS[0], parts.Widget.chunks.ord],
    ["queryStream", SLOTS[1], parts.Widget.chunks.ord],
  ]);
  const element = parts.Widget.chunks.streams[0].element;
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
  const client = codec.ScreenClient.bind(fake, scripted());
  const first = Array.fromAsync(client.slots(0)!.lines());
  const second = Array.fromAsync(client.slots(1)!.lines());
  assert.deepEqual(made(), [
    ["queryStream", SLOTS[0], parts.Widget.lines.ord],
    ["queryStream", SLOTS[1], parts.Widget.lines.ord],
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
  const client = codec.ScreenClient.bind(fake, scripted());
  const first = client.slots(0)!.put();
  const second = client.slots(1)!.put();
  assert.deepEqual(made(), [
    ["commandStream", SLOTS[0], parts.Widget.put.ord],
    ["commandStream", SLOTS[1], parts.Widget.put.ord],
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
  const client = codec.ScreenClient.bind(fake, scripted());
  const first = client.slots(0)!.send();
  const second = client.slots(1)!.send();
  assert.deepEqual(made(), [
    ["queryWithUpload", SLOTS[0], parts.Widget.send.ord],
    ["queryWithUpload", SLOTS[1], parts.Widget.send.ord],
  ]);
  const one = first.upload.getWriter();
  const two = second.upload.getWriter();
  const pair = (value: number) => ({ a: level(value), b: level(value) });
  await two.write(pair(2));
  await one.write(pair(1));
  await one.close();
  await two.close();
  const element = parts.Widget.send.streams[0].element;
  assert.deepEqual(uploads.map((chunks) => chunks.map(element.decode)), [
    [pair(1)],
    [pair(2)],
  ]);
  answers[1](parts.Widget.send.reply.encode(level(20)));
  answers[0](parts.Widget.send.reply.encode(level(10)));
  assert.equal(await first.reply, level(10));
  assert.equal(await second.reply, level(20));
});

Deno.test("bind of the outer class refuses a port without StreamCaller", () => {
  const plain: Caller & SignalReader & EventSource = port();
  // A type check only, so the closure is not called. `Screen` has no call of
  // its own: the need comes from the views of its nested members.
  const _bind = () =>
    // @ts-expect-error: a nested stream member needs a `StreamCaller`
    codec.ScreenClient.bind(plain, scripted());
});

Deno.test("a nested interface of a package that declares no type streams its text under its instance number", async () => {
  const { fake, replies, made } = streaming();
  const client = codec.ScreenClient.bind(fake, scripted());
  const tail = Array.fromAsync(client.pipe().tail());
  assert.deepEqual(made(), [["queryStream", PIPE, pipes.Pipe.tail.ord]]);
  replies[0].enqueue(new TextEncoder().encode("flow"));
  replies[0].close();
  assert.equal((await tail).join(""), "flow");
});

const RACK = 7;
const KNOB = 8;
const RACK_WIDGET = 9;

const gain = (value: number) => value as r.Gain;

/** A port and a client of the service with an inline body. */
function racked() {
  const streams = streaming();
  const codecOfRack: Codec = {
    ...scripted(),
    catalogHash: rack.CATALOG_HASH.slice(),
  };
  const client = rack.RackClient.bind(streams.fake, codecOfRack);
  return { ...streams, client, codecOfRack };
}

Deno.test("the client of an inline service body sends its command, its query and its nested calls", async () => {
  const { fake, client, made } = racked();
  fake.onQuery = () => Promise.resolve(rack.Rack.echo.reply.encode(gain(3)));
  await client.setGain(gain(2));
  assert.equal(await client.echo(gain(1)), gain(3));
  await client.knob().subscribeGain();
  await client.widget().setLevel(level(5));
  assert.deepEqual(made(), [
    ["command", RACK, rack.Rack.setGain.ord],
    ["query", RACK, rack.Rack.echo.ord],
    ["subscribe", KNOB, rack.Knob.gain.ord],
    ["command", RACK_WIDGET, parts.Widget.setLevel.ord],
  ]);
});

Deno.test("signalChecks covers the signals of an inline service body and of its nested members", () => {
  const { codecOfRack } = racked();
  assert.deepEqual(
    rack.signalChecks(codecOfRack).map((entry) =>
      `${entry.iface}/${entry.ord}`
    ),
    [
      `${rack.Knob.iface}/${rack.Knob.gain.ord}`,
      `${RACK}/${rack.Rack.level.ord}`,
      `${KNOB}/${rack.Knob.gain.ord}`,
      `${RACK_WIDGET}/${parts.Widget.level.ord}`,
    ],
  );
});

Deno.test("the signal and the events of an inline service body are delivered", async () => {
  const { fake, client } = racked();
  await client.subscribeLevel();
  fake.publish(
    RACK,
    rack.Rack.level.ord,
    live(rack.Rack.level.payload.encode(gain(4))),
  );
  assert.equal(client.level().value, gain(4));
  const seen: rack.RackEvent[] = [];
  client.onEvent((event) => seen.push(event));
  fake.occur({
    iface: RACK,
    ord: rack.Rack.tripped.ord,
    envelope,
    payload: rack.Rack.tripped.payload.encode(gain(6)),
  });
  fake.occur(moved(RACK_WIDGET, 40));
  assert.deepEqual(seen.map((event) => event.event), ["tripped", "widget"]);
});

Deno.test("the stream and the upload of an inline service body reach its number", async () => {
  const { replies, uploads, client, made } = racked();
  const lines = Array.fromAsync(client.lines());
  const put = client.put();
  assert.deepEqual(made(), [
    ["queryStream", RACK, rack.Rack.lines.ord],
    ["commandStream", RACK, rack.Rack.put.ord],
  ]);
  replies[0].enqueue(new TextEncoder().encode("rack"));
  replies[0].close();
  const writer = put.upload.getWriter();
  await writer.write(Uint8Array.of(9));
  await writer.close();
  await put.accepted;
  assert.equal((await lines).join(""), "rack");
  assert.deepEqual(uploads, [[Uint8Array.of(9)]]);
});
