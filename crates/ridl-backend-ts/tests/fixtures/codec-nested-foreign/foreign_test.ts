// The views of the nested interface members of `Screen`, whose interface
// `Widget` another package of the unit declares, over the in-process fake port
// of the runtime package and a scripted codec. The instance numbers are the
// numbers of the fixture's `interfaces.lock`: the instances of `Screen.slots`
// are 2 and 3. The recipe `_codec-ts-check` copies this file beside the
// generated files.

import assert from "node:assert/strict";
import {
  type Codec,
  type RawOccurrence,
  type RawSample,
} from "@driftsys/ridl-runtime";
import type { InterfaceTable } from "@driftsys/ridl-transport-ws";
import { FakePort } from "@ridl-runtime-test/tests/fake_port.ts";
import * as codec from "./demo.codec.ts";
import * as parts from "./demo.parts.codec.ts";
import type * as t from "./demo.parts.ts";

const SLOTS = [2, 3];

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
