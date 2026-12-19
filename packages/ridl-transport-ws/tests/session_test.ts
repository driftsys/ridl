import assert from "node:assert/strict";
import { isDeepStrictEqual } from "node:util";
import {
  AttachError,
  AttachRefused,
  BLOCK_BYTES,
  connect,
  decode,
  encode,
  Kind,
  ProtocolError,
  SessionError,
  SUBPROTOCOL,
  SUBPROTOCOL_V1,
  SUBPROTOCOL_V3,
} from "../mod.ts";
import type {
  ConnectOptions,
  Frame,
  InterfaceTable,
  Note,
  Occurrence,
  PublishState,
  Sample,
  Session,
  Target,
} from "../mod.ts";
import { FakeSocket } from "./fake_socket.ts";
import {
  BLOCK_LAST,
  BLOCK_ONE,
  blockMessage,
  blockViolations,
  concat,
  pattern,
  sha256,
} from "./block_vectors.ts";

const HASH = Uint8Array.from({ length: 32 }, (_, i) => i);
const SIGNAL: Target = { kind: Kind.Signal, iface: 1, ord: 2 };
const EVENT: Target = { kind: Kind.Event, iface: 1, ord: 3 };
const FIXED: Target = { kind: Kind.Fixed, iface: 1, ord: 5 };

interface Harness {
  socket: FakeSocket;
  sockets: FakeSocket[];
  pending: Promise<Session>;
  notes: Note[];
  publishes: { target: Target; sample: Sample }[];
  occurrences: Occurrence[];
}

function start(name = "veh.cabin", extra: Partial<ConnectOptions> = {}) {
  const sockets: FakeSocket[] = [];
  const notes: Note[] = [];
  const publishes: { target: Target; sample: Sample }[] = [];
  const occurrences: Occurrence[] = [];
  const pending = connect("ws://127.0.0.1:9000", {
    catalog: { name, hash: HASH },
    onPublish: (target, sample) => publishes.push({ target, sample }),
    onOccurrence: (o) => occurrences.push(o),
    onNote: (n) => notes.push(n),
    webSocket: (url, protocols) => {
      const socket = new FakeSocket(url, protocols);
      sockets.push(socket);
      return socket as unknown as WebSocket;
    },
    ...extra,
  });
  return { sockets, pending, notes, publishes, occurrences };
}

async function attached(
  protocol = SUBPROTOCOL,
): Promise<Harness & { session: Session }> {
  const h = start();
  const socket = h.sockets[0];
  socket.open(protocol);
  socket.deliver({ form: "attached", outcome: { outcome: "accepted" } });
  const session = await h.pending;
  return { ...h, socket, session };
}

function frames(socket: FakeSocket): Frame[] {
  return socket.sent.map((bytes) => {
    const d = decode(bytes);
    assert.ok(d.ok, "the session sent a message that does not decode");
    return d.frame;
  });
}

function lastSent(socket: FakeSocket): Frame {
  const all = frames(socket);
  return all[all.length - 1];
}

function publish(target: Target, seq: bigint, state: PublishState): Frame {
  return {
    form: "publish",
    target,
    envelope: { stamp: 100n + seq, seq },
    state,
  };
}

function live(target: Target, seq: bigint, payload: number[]): Frame {
  return publish(target, seq, {
    provenance: "live",
    payload: Uint8Array.from(payload),
  });
}

function occurrence(target: Target, seq: bigint, payload: number[]): Frame {
  return {
    form: "occurrence",
    target,
    envelope: { stamp: 200n + seq, seq },
    payload: Uint8Array.from(payload),
  };
}

function accepted(target: Target): Frame {
  return { form: "answer", target, outcome: { outcome: "accepted" } };
}

function refusedAnswer(target: Target): Frame {
  return {
    form: "answer",
    target,
    outcome: {
      outcome: "contract",
      contract: { category: "unknown-interaction" },
    },
  };
}

function isFailure(category: string) {
  return (e: unknown) =>
    e instanceof SessionError && e.failure.category === category;
}

const unknownInteraction = (e: unknown) =>
  e instanceof SessionError &&
  e.failure.category === "contract" &&
  e.failure.contract.category === "unknown-interaction";

async function subscribed(h: Harness & { session: Session }, t: Target) {
  const done = h.session.subscribe(t);
  h.socket.deliver(accepted(t));
  await done;
}

Deno.test("connect offers ridl-ws-v3, ridl-ws-v2 then ridl-ws-v1 and attaches with frame version 2 on ridl-ws-v2", async () => {
  const h = start();
  assert.equal(h.sockets.length, 1);
  const socket = h.sockets[0];
  assert.equal(socket.url, "ws://127.0.0.1:9000");
  assert.deepEqual(socket.protocols, [
    "ridl-ws-v3",
    "ridl-ws-v2",
    "ridl-ws-v1",
  ]);
  assert.equal(socket.binaryType, "arraybuffer");
  assert.equal(socket.sent.length, 0);
  socket.open("ridl-ws-v2");
  assert.deepEqual(frames(socket), [{
    form: "attach",
    frameVersion: 2,
    encoding: 2,
    hash: HASH,
    name: "veh.cabin",
  }]);
  socket.deliver({ form: "attached", outcome: { outcome: "accepted" } });
  await h.pending;
  assert.deepEqual(h.notes, []);
});

Deno.test("the session attaches with frame version 1 when the server selects ridl-ws-v1", async () => {
  const h = start();
  const socket = h.sockets[0];
  socket.open("ridl-ws-v1");
  assert.deepEqual(frames(socket), [{
    form: "attach",
    frameVersion: 1,
    encoding: 2,
    hash: HASH,
    name: "veh.cabin",
  }]);
  socket.deliver({ form: "attached", outcome: { outcome: "accepted" } });
  await h.pending;
  assert.deepEqual(h.notes, []);
});

Deno.test("connect rejects with no-subprotocol and closes without a code when the server selected none", async () => {
  const h = start();
  const socket = h.sockets[0];
  socket.open("");
  await assert.rejects(
    h.pending,
    (e: unknown) => e instanceof ProtocolError && e.cause === "no-subprotocol",
  );
  assert.deepEqual(socket.closes, [{}]);
  assert.equal(socket.sent.length, 0);
  assert.deepEqual(h.notes, [{
    note: "violation",
    violation: "no-subprotocol",
  }]);
});

Deno.test("a server that selects a subprotocol the client did not offer is a no-subprotocol violation", async () => {
  const h = start();
  const socket = h.sockets[0];
  socket.open("ridl-ws-v4");
  await assert.rejects(
    h.pending,
    (e: unknown) => e instanceof ProtocolError && e.cause === "no-subprotocol",
  );
  assert.deepEqual(socket.closes, [{}]);
  assert.equal(socket.sent.length, 0);
  assert.deepEqual(h.notes, [{
    note: "violation",
    violation: "no-subprotocol",
  }]);
});

Deno.test("a block on a frame version 1 session is an unknown-code violation", async () => {
  const h = await attached(SUBPROTOCOL_V1);
  const reading = h.session.read(FIXED);
  // Handled now, so that a failed assertion below is reported as itself.
  const down = assert.rejects(reading, isFailure("down"));
  h.socket.deliver(BLOCK_ONE);
  assert.deepEqual(h.socket.closes, [{}]);
  assert.deepEqual(h.notes, [{ note: "violation", violation: "unknown-code" }]);
  await down;
});

Deno.test("a malformed form 11 message on a frame version 1 session is an unknown-code violation", async () => {
  const lastLong = blockViolations().find((v) => v.id === "bad-last-long");
  assert.ok(lastLong);
  for (const message of [lastLong.message, Uint8Array.of(11)]) {
    const h = await attached(SUBPROTOCOL_V1);
    h.socket.deliver(message);
    assert.deepEqual(h.socket.closes, [{}]);
    assert.deepEqual(h.notes, [{
      note: "violation",
      violation: "unknown-code",
    }]);
  }
  // Before `attached`: the block is refused as an unknown form, not as an
  // unexpected one.
  const h = start();
  const socket = h.sockets[0];
  socket.open(SUBPROTOCOL_V1);
  socket.deliver(BLOCK_ONE);
  await assert.rejects(
    h.pending,
    (e: unknown) => e instanceof ProtocolError && e.cause === "unknown-code",
  );
  assert.deepEqual(socket.closes, [{}]);
  assert.deepEqual(h.notes, [{ note: "violation", violation: "unknown-code" }]);
});

Deno.test("a stream form on a frame version 1 or 2 session is an unknown-code violation", async () => {
  const target: Target = { kind: Kind.Query, iface: 1, ord: 10 };
  const envelope = { stamp: 1n, seq: 1n };
  const streamFrames: Frame[] = [
    {
      form: "chunk",
      target,
      envelope,
      correlation: 1n,
      stream: 0,
      payload: Uint8Array.of(1),
    },
    {
      form: "stream_end",
      target,
      envelope,
      correlation: 1n,
      stream: 0,
      outcome: { kind: "end" },
    },
    { form: "stream_credit", target, correlation: 1n, stream: 0, credit: 1 },
  ];
  for (const protocol of [SUBPROTOCOL_V1, SUBPROTOCOL]) {
    for (const frame of streamFrames) {
      const h = await attached(protocol);
      h.socket.deliver(frame);
      assert.deepEqual(h.socket.closes, [{}]);
      assert.deepEqual(h.notes, [{
        note: "violation",
        violation: "unknown-code",
      }]);
    }
    // Before `attached`, as after it.
    const h = start();
    const socket = h.sockets[0];
    socket.open(protocol);
    socket.deliver(streamFrames[0]);
    await assert.rejects(
      h.pending,
      (e: unknown) => e instanceof ProtocolError && e.cause === "unknown-code",
    );
  }
});

Deno.test("a malformed form 11 message on a frame version 2 session is the decoder's violation", async () => {
  const lastLong = blockViolations().find((v) => v.id === "bad-last-long");
  assert.ok(lastLong);
  const cases: [Uint8Array, string][] = [
    [lastLong.message, "bad-block"],
    [Uint8Array.of(11), "too-short"],
  ];
  for (const [message, violation] of cases) {
    const h = await attached(SUBPROTOCOL);
    h.socket.deliver(message);
    assert.deepEqual(h.socket.closes, [{}]);
    assert.deepEqual(h.notes, [{ note: "violation", violation }]);
  }
});

Deno.test("connect rejects with AttachRefused catalog-mismatch and closed reports the refusal", async () => {
  const h = start();
  const socket = h.sockets[0];
  socket.open(SUBPROTOCOL);
  socket.deliver({
    form: "attached",
    outcome: { outcome: "refused", reason: "catalog-mismatch" },
  });
  let refusal: AttachRefused | undefined;
  await h.pending.catch((e) => {
    refusal = e;
  });
  assert.ok(refusal instanceof AttachRefused);
  assert.equal(refusal.reason, "catalog-mismatch");
  socket.serverClose(1000);
  assert.deepEqual(await refusal.closed, {
    code: 1000,
    reason: "",
    refused: "catalog-mismatch",
  });
});

Deno.test("connect rejects a 256-byte name and opens no socket", async () => {
  // 85 three-byte characters are 255 bytes: accepted.
  const ok = start("€".repeat(85));
  assert.equal(ok.sockets.length, 1);
  ok.sockets[0].open(SUBPROTOCOL);
  const sent = lastSent(ok.sockets[0]);
  assert.equal(sent.form === "attach" && sent.name, "€".repeat(85));

  for (const name of ["€".repeat(85) + "a", "a".repeat(256)]) {
    const h = start(name);
    await assert.rejects(
      h.pending,
      (e: unknown) => e instanceof AttachError && e.reason === "too-long",
    );
    assert.equal(h.sockets.length, 0);
  }
});

Deno.test("a first message other than attached is a violation that closes without a code", async () => {
  const h = start();
  const socket = h.sockets[0];
  socket.open(SUBPROTOCOL);
  socket.deliver(accepted(SIGNAL));
  await assert.rejects(
    h.pending,
    (e: unknown) => e instanceof ProtocolError && e.cause === "unexpected-form",
  );
  assert.deepEqual(socket.closes, [{}]);
  assert.deepEqual(h.notes, [{
    note: "violation",
    violation: "unexpected-form",
  }]);
});

Deno.test("a text message is a violation", async () => {
  const h = await attached();
  h.socket.deliver("hello");
  assert.deepEqual(h.socket.closes, [{}]);
  assert.deepEqual(h.notes, [{ note: "violation", violation: "text-message" }]);
  await assert.rejects(h.session.subscribe(SIGNAL), isFailure("down"));
  h.socket.serverClose(1005);
  assert.deepEqual(await h.session.closed, {
    code: 1005,
    reason: "",
    violation: "text-message",
  });
});

Deno.test("subscribe of a signal resolves on answer accepted, and the first publish is held", async () => {
  const h = await attached();
  const done = h.session.subscribe(SIGNAL);
  assert.deepEqual(lastSent(h.socket), { form: "subscribe", target: SIGNAL });
  h.socket.deliver(accepted(SIGNAL));
  await done;
  assert.equal(h.session.sample(1, 2), undefined);
  h.socket.deliver(publish(SIGNAL, 0n, { provenance: "init" }));
  const expected: Sample = {
    provenance: "init",
    envelope: { stamp: 100n, seq: 0n },
    payload: null,
    lastGood: null,
  };
  assert.deepEqual(h.session.sample(1, 2), expected);
  assert.deepEqual(h.publishes, [{ target: SIGNAL, sample: expected }]);
  assert.deepEqual(h.notes, []);
});

Deno.test("subscribe rejects with contract unknown-interaction on a refusing answer", async () => {
  const h = await attached();
  const done = h.session.subscribe(SIGNAL);
  h.socket.deliver(refusedAnswer(SIGNAL));
  await assert.rejects(done, unknownInteraction);
  h.socket.deliver(live(SIGNAL, 1n, [1]));
  assert.equal(h.session.sample(1, 2), undefined);
  assert.deepEqual(h.notes.map((n) => n.note === "discarded" && n.reason), [
    "not-subscribed",
  ]);
});

Deno.test("a publish whose seq is below the held one is discarded as stale", async () => {
  const h = await attached();
  await subscribed(h, SIGNAL);
  h.socket.deliver(live(SIGNAL, 3n, [1]));
  const older = live(SIGNAL, 2n, [3]);
  h.socket.deliver(older);
  assert.deepEqual(h.session.sample(1, 2)?.payload, Uint8Array.from([1]));
  assert.deepEqual(h.notes, [
    { note: "discarded", reason: "stale", frame: older },
  ]);
  h.socket.deliver(live(SIGNAL, 4n, [4]));
  assert.deepEqual(h.session.sample(1, 2)?.payload, Uint8Array.from([4]));
  assert.equal(h.publishes.length, 2);
});

Deno.test("a duplicate publish, with the held seq and payload, is dropped and not recorded", async () => {
  const h = await attached();
  await subscribed(h, SIGNAL);
  h.socket.deliver(live(SIGNAL, 3n, [1]));
  const held = h.session.sample(1, 2);
  // The server reuses a seq only for an identical sample, except `Init`, which
  // always carries seq 0: a seq equal to the held one is dropped.
  h.socket.deliver(live(SIGNAL, 3n, [1]));
  assert.equal(h.session.sample(1, 2), held);
  assert.deepEqual(h.notes, []);
  assert.equal(h.publishes.length, 1);
});

Deno.test("an Init publish with seq 0 while an Init with seq 0 is held is dropped and not recorded", async () => {
  const h = await attached();
  await subscribed(h, SIGNAL);
  h.socket.deliver(publish(SIGNAL, 0n, { provenance: "init" }));
  const held = h.session.sample(1, 2);
  assert.equal(held?.provenance, "init");
  h.socket.deliver(publish(SIGNAL, 0n, { provenance: "init" }));
  assert.equal(h.session.sample(1, 2), held);
  assert.deepEqual(h.notes, []);
  assert.equal(h.publishes.length, 1);
});

Deno.test("unsubscribe drops the held sample, and a later subscribe starts from the next publish", async () => {
  const h = await attached();
  await subscribed(h, SIGNAL);
  h.socket.deliver(live(SIGNAL, 5n, [5]));
  h.session.unsubscribe(SIGNAL);
  assert.deepEqual(lastSent(h.socket), { form: "unsubscribe", target: SIGNAL });
  assert.equal(h.session.sample(1, 2), undefined);
  const inFlight = live(SIGNAL, 6n, [6]);
  h.socket.deliver(inFlight);
  assert.deepEqual(h.notes, [
    { note: "discarded", reason: "not-subscribed", frame: inFlight },
  ]);
  await subscribed(h, SIGNAL);
  // A seq below the one held before the unsubscribe is accepted.
  h.socket.deliver(live(SIGNAL, 1n, [7]));
  assert.deepEqual(h.session.sample(1, 2)?.payload, Uint8Array.from([7]));
  assert.equal(h.session.sample(1, 2)?.envelope.seq, 1n);
});

Deno.test("read of an unsubscribed signal settles with the publish and holds nothing", async () => {
  const h = await attached();
  const reading = h.session.read(SIGNAL);
  assert.deepEqual(lastSent(h.socket), { form: "read", target: SIGNAL });
  h.socket.deliver(live(SIGNAL, 7n, [0xaa]));
  assert.deepEqual(await reading, {
    provenance: "live",
    envelope: { stamp: 107n, seq: 7n },
    payload: Uint8Array.from([0xaa]),
    lastGood: Uint8Array.from([0xaa]),
  });
  assert.equal(h.session.sample(1, 2), undefined);
  assert.deepEqual(h.publishes, []);
  assert.deepEqual(h.notes, []);
});

Deno.test("read of a subscribed signal settles with the publish and updates the held sample", async () => {
  const h = await attached();
  await subscribed(h, SIGNAL);
  h.socket.deliver(live(SIGNAL, 1n, [1]));
  const reading = h.session.read(SIGNAL);
  h.socket.deliver(live(SIGNAL, 2n, [2]));
  const sample = await reading;
  assert.equal(sample.envelope.seq, 2n);
  assert.deepEqual(h.session.sample(1, 2), sample);
  assert.equal(h.publishes.length, 2);
  assert.deepEqual(h.publishes[1], { target: SIGNAL, sample });
  assert.deepEqual(h.notes, []);
});

Deno.test("read of a fixed settles with a live publish whose seq is 0", async () => {
  const h = await attached();
  const reading = h.session.read(FIXED);
  assert.deepEqual(lastSent(h.socket), { form: "read", target: FIXED });
  h.socket.deliver(live(FIXED, 0n, [0xf0, 0x0d]));
  assert.deepEqual(await reading, {
    provenance: "live",
    envelope: { stamp: 100n, seq: 0n },
    payload: Uint8Array.from([0xf0, 0x0d]),
    lastGood: Uint8Array.from([0xf0, 0x0d]),
  });
  assert.equal(h.session.sample(1, 5), undefined);
  assert.deepEqual(h.publishes, []);
  assert.deepEqual(h.notes, []);
});

Deno.test("a refused read rejects with contract unknown-interaction", async () => {
  const h = await attached();
  const reading = h.session.read(EVENT);
  assert.deepEqual(lastSent(h.socket), { form: "read", target: EVENT });
  h.socket.deliver(refusedAnswer(EVENT));
  await assert.rejects(reading, unknownInteraction);
  assert.deepEqual(h.notes, []);
});

Deno.test("two reads of one signal settle with one publish", async () => {
  const h = await attached();
  const first = h.session.read(SIGNAL);
  const second = h.session.read(SIGNAL);
  h.socket.deliver(live(SIGNAL, 4n, [4]));
  const [a, b] = await Promise.all([first, second]);
  assert.equal(a.envelope.seq, 4n);
  assert.deepEqual(a, b);
  // The second publish has no read waiting for it.
  h.socket.deliver(live(SIGNAL, 5n, [5]));
  assert.deepEqual(h.notes.map((n) => n.note === "discarded" && n.reason), [
    "not-subscribed",
  ]);
});

Deno.test("an occurrence of a subscribed event is delivered with its payload", async () => {
  const h = await attached();
  await subscribed(h, EVENT);
  h.socket.deliver(occurrence(EVENT, 1n, [9, 8]));
  assert.deepEqual(h.occurrences, [{
    iface: 1,
    ord: 3,
    envelope: { stamp: 201n, seq: 1n },
    payload: Uint8Array.from([9, 8]),
  }]);
  assert.deepEqual(h.notes, []);
});

Deno.test("a gap in an event's seq is recorded as a loss and the occurrence is delivered", async () => {
  const h = await attached();
  await subscribed(h, EVENT);
  h.socket.deliver(occurrence(EVENT, 1n, [1]));
  // The smallest gap: one occurrence missing.
  h.socket.deliver(occurrence(EVENT, 3n, [3]));
  assert.deepEqual(h.notes, [
    { note: "loss", iface: 1, ord: 3, expected: 2n, received: 3n },
  ]);
  assert.deepEqual(h.occurrences.map((o) => o.envelope.seq), [1n, 3n]);
  const repeat = occurrence(EVENT, 3n, [3]);
  h.socket.deliver(repeat);
  assert.deepEqual(h.notes[1], {
    note: "discarded",
    reason: "stale",
    frame: repeat,
  });
  assert.equal(h.occurrences.length, 2);
  // The next seq in order records nothing.
  h.socket.deliver(occurrence(EVENT, 4n, [4]));
  assert.equal(h.occurrences.length, 3);
  assert.equal(h.notes.length, 2);
});

Deno.test("an occurrence of an unsubscribed event is discarded", async () => {
  const h = await attached();
  const frame = occurrence(EVENT, 1n, [1]);
  h.socket.deliver(frame);
  assert.equal(h.occurrences.length, 0);
  assert.deepEqual(h.notes, [
    { note: "discarded", reason: "not-subscribed", frame },
  ]);
  await subscribed(h, EVENT);
  h.socket.deliver(occurrence(EVENT, 5n, [5]));
  h.session.unsubscribe(EVENT);
  assert.deepEqual(lastSent(h.socket), { form: "unsubscribe", target: EVENT });
  const inFlight = occurrence(EVENT, 6n, [6]);
  h.socket.deliver(inFlight);
  assert.deepEqual(h.notes[1], {
    note: "discarded",
    reason: "not-subscribed",
    frame: inFlight,
  });
  // The unsubscribe dropped the last seq: seq 1 is neither stale nor a loss.
  await subscribed(h, EVENT);
  h.socket.deliver(frame);
  assert.deepEqual(h.occurrences.map((o) => o.envelope.seq), [5n, 1n]);
  assert.equal(h.notes.length, 2);
});

Deno.test("a publish with bytes after a header that carries no payload is discarded and the session continues", async () => {
  const h = await attached();
  await subscribed(h, SIGNAL);
  // An `Init` publish, which carries no payload, with one byte too many.
  const init = encode(publish(SIGNAL, 1n, { provenance: "init" }));
  const header = new Uint8Array(init.length + 1);
  header.set(init);
  header[init.length] = 0xee;
  h.socket.deliver(header);
  assert.deepEqual(h.notes, [{
    note: "discarded",
    reason: "unexpected-payload",
  }]);
  assert.deepEqual(h.socket.closes, []);
  assert.equal(h.session.sample(1, 2), undefined);
  h.socket.deliver(live(SIGNAL, 2n, [2]));
  assert.equal(h.session.sample(1, 2)?.envelope.seq, 2n);
});

Deno.test("close sends 1000 and closed resolves", async () => {
  const h = await attached();
  h.session.close();
  assert.deepEqual(h.socket.closes, [{ code: 1000 }]);
  await assert.rejects(h.session.read(SIGNAL), isFailure("down"));
  h.socket.serverClose(1000);
  assert.deepEqual(await h.session.closed, { code: 1000, reason: "" });
  assert.deepEqual(h.notes, []);
});

Deno.test("a server close rejects a waiting subscribe and read with down", async () => {
  const h = await attached();
  const subscribing = h.session.subscribe(SIGNAL);
  const reading = h.session.read(FIXED);
  const sent = h.socket.sent.length;
  h.socket.serverClose(1001, "going away");
  await assert.rejects(subscribing, isFailure("down"));
  await assert.rejects(reading, isFailure("down"));
  await assert.rejects(h.session.subscribe(EVENT), isFailure("down"));
  assert.equal(h.socket.sent.length, sent);
  assert.deepEqual(await h.session.closed, {
    code: 1001,
    reason: "going away",
  });
});

Deno.test("an answer with no subscribe waiting is discarded as unexpected-answer", async () => {
  const h = await attached();
  const none = accepted(SIGNAL);
  h.socket.deliver(none);
  // An accepted answer does not settle a read: a fulfilled read has no answer.
  const reading = h.session.read(SIGNAL);
  const forRead = accepted(SIGNAL);
  h.socket.deliver(forRead);
  assert.deepEqual(h.notes, [
    { note: "discarded", reason: "unexpected-answer", frame: none },
    { note: "discarded", reason: "unexpected-answer", frame: forRead },
  ]);
  h.socket.deliver(live(SIGNAL, 1n, [1]));
  assert.equal((await reading).envelope.seq, 1n);
  assert.equal(h.session.sample(1, 2), undefined);
});

Deno.test("a connection error rejects a waiting read with down and closed reports 1006", async () => {
  const h = await attached();
  const reading = h.session.read(SIGNAL);
  h.socket.error();
  await assert.rejects(reading, isFailure("down"));
  await assert.rejects(h.session.read(SIGNAL), isFailure("down"));
  h.socket.serverClose(1000);
  assert.deepEqual(await h.session.closed, { code: 1006, reason: "" });
});

/** Runs `body` with a handler that keeps reported errors from failing the test. */
async function catchingReported(
  body: (seen: unknown[]) => Promise<void>,
): Promise<void> {
  const seen: unknown[] = [];
  const handler = (e: ErrorEvent) => {
    e.preventDefault();
    seen.push(e.error);
  };
  globalThis.addEventListener("error", handler);
  try {
    await body(seen);
  } finally {
    globalThis.removeEventListener("error", handler);
  }
}

async function attachedWith(extra: Partial<ConnectOptions>) {
  const h = start("veh.cabin", extra);
  const socket = h.sockets[0];
  socket.open(SUBPROTOCOL);
  socket.deliver({ form: "attached", outcome: { outcome: "accepted" } });
  return { ...h, socket, session: await h.pending };
}

Deno.test("an unsubscribe sent before the subscribe's answer leaves the signal unsubscribed", async () => {
  const h = await attached();
  const subscribing = h.session.subscribe(SIGNAL);
  h.session.unsubscribe(SIGNAL);
  h.socket.deliver(accepted(SIGNAL));
  await subscribing;
  const inFlight = live(SIGNAL, 1n, [1]);
  h.socket.deliver(inFlight);
  assert.equal(h.session.sample(1, 2), undefined);
  assert.deepEqual(h.publishes, []);
  assert.deepEqual(h.notes, [
    { note: "discarded", reason: "not-subscribed", frame: inFlight },
  ]);
});

Deno.test("an unsubscribe sent before the subscribe's answer leaves the event unsubscribed", async () => {
  const h = await attached();
  const subscribing = h.session.subscribe(EVENT);
  h.session.unsubscribe(EVENT);
  h.socket.deliver(accepted(EVENT));
  await subscribing;
  const frame = occurrence(EVENT, 1n, [1]);
  h.socket.deliver(frame);
  assert.deepEqual(h.occurrences, []);
  assert.deepEqual(h.notes, [
    { note: "discarded", reason: "not-subscribed", frame },
  ]);
});

Deno.test("a throwing onNote on a violation still closes without a code and rejects with down", async () => {
  await catchingReported(async (seen) => {
    const h = await attachedWith({
      onNote: () => {
        throw new Error("listener failed");
      },
    });
    const reading = h.session.read(SIGNAL);
    h.socket.deliver("hello");
    assert.deepEqual(h.socket.closes, [{}]);
    await assert.rejects(reading, isFailure("down"));
    await assert.rejects(h.session.read(SIGNAL), isFailure("down"));
    assert.equal(seen.length, 1);
    assert.equal((seen[0] as Error).message, "listener failed");
    h.socket.serverClose(1005);
    assert.deepEqual(await h.session.closed, {
      code: 1005,
      reason: "",
      violation: "text-message",
    });
  });
});

Deno.test("a throwing onNote on a loss records the loss once and delivers every occurrence", async () => {
  await catchingReported(async (seen) => {
    const notes: Note[] = [];
    const h = await attachedWith({
      onNote: (n) => {
        notes.push(n);
        throw new Error("listener failed");
      },
    });
    await subscribed(h, EVENT);
    for (const seq of [1n, 3n, 4n]) {
      h.socket.deliver(occurrence(EVENT, seq, [Number(seq)]));
    }
    assert.deepEqual(h.occurrences.map((o) => o.envelope.seq), [1n, 3n, 4n]);
    assert.deepEqual(notes, [
      { note: "loss", iface: 1, ord: 3, expected: 2n, received: 3n },
    ]);
    assert.equal(seen.length, 1);
  });
});

Deno.test("a throwing onPublish and onOccurrence do not stop the session updating its state", async () => {
  await catchingReported(async (seen) => {
    const notes: Note[] = [];
    const h = await attachedWith({
      onPublish: () => {
        throw new Error("publish listener failed");
      },
      onOccurrence: () => {
        throw new Error("occurrence listener failed");
      },
      onNote: (n) => notes.push(n),
    });
    await subscribed(h, SIGNAL);
    await subscribed(h, EVENT);
    h.socket.deliver(live(SIGNAL, 1n, [1]));
    h.socket.deliver(live(SIGNAL, 2n, [2]));
    assert.equal(h.session.sample(1, 2)?.envelope.seq, 2n);
    h.socket.deliver(occurrence(EVENT, 1n, [1]));
    h.socket.deliver(occurrence(EVENT, 2n, [2]));
    const repeat = occurrence(EVENT, 2n, [2]);
    h.socket.deliver(repeat);
    // seq 1 then 2 recorded no loss, and the repeat of 2 is stale.
    assert.deepEqual(notes, [
      { note: "discarded", reason: "stale", frame: repeat },
    ]);
    assert.equal(seen.length, 4);
  });
});

Deno.test("a second attached is a violation that closes without a code", async () => {
  const h = await attached();
  h.socket.deliver({ form: "attached", outcome: { outcome: "accepted" } });
  assert.deepEqual(h.socket.closes, [{}]);
  assert.deepEqual(h.notes, [{
    note: "violation",
    violation: "unexpected-form",
  }]);
});

Deno.test("a consumer-to-provider form from the server is a violation that closes without a code", async () => {
  const h = await attached();
  h.socket.deliver({ form: "subscribe", target: SIGNAL });
  assert.deepEqual(h.socket.closes, [{}]);
  assert.deepEqual(h.notes, [{
    note: "violation",
    violation: "unexpected-form",
  }]);
});

Deno.test("a malformed binary message after attach is a violation", async () => {
  const h = await attached();
  const reading = h.session.read(SIGNAL);
  h.socket.deliver(new Uint8Array([0x07, 0x01, 1]));
  assert.deepEqual(h.socket.closes, [{}]);
  assert.deepEqual(h.notes, [{ note: "violation", violation: "too-short" }]);
  await assert.rejects(reading, isFailure("down"));
});

Deno.test("a duplicate publish that answers a read of a subscribed signal settles the read and leaves the held sample", async () => {
  const h = await attached();
  await subscribed(h, SIGNAL);
  h.socket.deliver(live(SIGNAL, 3n, [3]));
  const held = h.session.sample(1, 2);
  const reading = h.session.read(SIGNAL);
  h.socket.deliver(live(SIGNAL, 3n, [3]));
  const sample = await reading;
  assert.deepEqual(sample.payload, Uint8Array.from([3]));
  assert.equal(h.session.sample(1, 2), held);
  assert.equal(h.publishes.length, 1);
  assert.deepEqual(h.notes, []);
});

Deno.test("a publish with a lower seq than the held one, while a read waits, settles the read, records nothing and leaves the held sample", async () => {
  const h = await attached();
  await subscribed(h, SIGNAL);
  h.socket.deliver(live(SIGNAL, 3n, [3]));
  const held = h.session.sample(1, 2);
  const reading = h.session.read(SIGNAL);
  h.socket.deliver(live(SIGNAL, 2n, [2]));
  const sample = await reading;
  assert.equal(sample.envelope.seq, 2n);
  assert.deepEqual(sample.payload, Uint8Array.from([2]));
  assert.equal(h.session.sample(1, 2), held);
  assert.equal(h.publishes.length, 1);
  assert.deepEqual(h.notes, []);
});

Deno.test("a server close or an error before attached rejects the pending connect with down", async () => {
  const closing = start();
  closing.sockets[0].open(SUBPROTOCOL);
  closing.sockets[0].serverClose(1011, "internal error");
  await assert.rejects(closing.pending, isFailure("down"));

  const failing = start();
  failing.sockets[0].error();
  await assert.rejects(failing.pending, isFailure("down"));
});

Deno.test("a fixed publish on a subscribed signal's numbers does not touch the held sample", async () => {
  const h = await attached();
  await subscribed(h, SIGNAL);
  h.socket.deliver(live(SIGNAL, 1n, [1]));
  const held = h.session.sample(1, 2);
  const fixed: Target = { kind: Kind.Fixed, iface: 1, ord: 2 };
  const unsolicited = live(fixed, 5n, [5]);
  h.socket.deliver(unsolicited);
  const reading = h.session.read(fixed);
  h.socket.deliver(live(fixed, 6n, [6]));
  assert.deepEqual((await reading).payload, Uint8Array.from([6]));
  assert.equal(h.session.sample(1, 2), held);
  assert.equal(h.publishes.length, 1);
  assert.deepEqual(h.notes, [
    { note: "discarded", reason: "not-subscribed", frame: unsolicited },
  ]);
});

Deno.test("an occurrence of another kind on a subscribed event's numbers is not delivered", async () => {
  const h = await attached();
  await subscribed(h, EVENT);
  const other = occurrence({ kind: Kind.Signal, iface: 1, ord: 3 }, 1n, [1]);
  h.socket.deliver(other);
  assert.deepEqual(h.occurrences, []);
  assert.deepEqual(h.notes, [
    { note: "discarded", reason: "not-subscribed", frame: other },
  ]);
});

Deno.test("connect rejects, and does not throw, when the platform refuses the URL", async () => {
  let pending: Promise<Session> | undefined;
  assert.doesNotThrow(() => {
    pending = connect("not a url", { catalog: { name: "v", hash: HASH } });
  });
  await assert.rejects(
    pending!,
    (e: unknown) => e instanceof Error && e.name === "SyntaxError",
  );
});

Deno.test("a refused attach closes with 1000 when the server does not close, and closed resolves on the close event", async () => {
  const h = start();
  const socket = h.sockets[0];
  socket.open(SUBPROTOCOL);
  socket.deliver({
    form: "attached",
    outcome: { outcome: "refused", reason: "encoding-unsupported" },
  });
  let refusal: AttachRefused | undefined;
  await h.pending.catch((e) => {
    refusal = e;
  });
  assert.ok(refusal instanceof AttachRefused);
  // The client closes the connection itself.
  assert.deepEqual(socket.closes, [{ code: 1000 }]);
  // `closed` stays pending until the close event arrives.
  let settled = false;
  refusal.closed.then(() => {
    settled = true;
  });
  await Promise.resolve();
  await new Promise((r) => setTimeout(r, 0));
  assert.equal(settled, false);
  // The closing handshake the client started completes.
  socket.serverClose(1000);
  assert.deepEqual(await refusal.closed, {
    code: 1000,
    reason: "",
    refused: "encoding-unsupported",
  });
});

Deno.test("a refused attach ends the session: a later message records nothing", async () => {
  const h = start();
  const socket = h.sockets[0];
  socket.open(SUBPROTOCOL);
  socket.deliver({
    form: "attached",
    outcome: { outcome: "refused", reason: "catalog-mismatch" },
  });
  await assert.rejects(h.pending, AttachRefused);
  socket.deliver("hello");
  socket.deliver({ form: "attached", outcome: { outcome: "accepted" } });
  assert.deepEqual(h.notes, []);
  assert.deepEqual(socket.closes, [{ code: 1000 }]);
  socket.serverClose(1000);
});

Deno.test("a read of a subscribed signal settled by a live publish ignores its own reply with the same seq", async () => {
  const h = await attached();
  await subscribed(h, SIGNAL);
  const reading = h.session.read(SIGNAL);
  h.socket.deliver(live(SIGNAL, 6n, [6]));
  // The read's own reply: the server reuses the seq of the identical sample.
  h.socket.deliver(live(SIGNAL, 6n, [6]));
  const sample = await reading;
  assert.equal(sample.envelope.seq, 6n);
  assert.equal(h.session.sample(1, 2)?.envelope.seq, 6n);
  assert.equal(h.publishes.length, 1);
  assert.deepEqual(h.notes, []);
});

Deno.test("two different operations waiting on one identity are answered in order", async () => {
  const h = await attached();
  const subscribing = h.session.subscribe(SIGNAL);
  const reading = h.session.read(SIGNAL);
  h.socket.deliver(accepted(SIGNAL));
  h.socket.deliver(refusedAnswer(SIGNAL));
  assert.deepEqual(h.notes, []);
  await subscribing;
  await assert.rejects(reading, unknownInteraction);
});

Deno.test("a frame that arrives after close records nothing and leaves the violation unset", async () => {
  const h = await attached();
  h.session.close();
  h.socket.deliver("hello");
  h.socket.deliver(live(SIGNAL, 1n, [1]));
  assert.deepEqual(h.notes, []);
  assert.deepEqual(h.socket.closes, [{ code: 1000 }]);
  h.socket.serverClose(1000);
  assert.deepEqual(await h.session.closed, { code: 1000, reason: "" });
});

Deno.test("the default request stamp is the wall clock in microseconds", async () => {
  const h = await attached();
  const before = BigInt(Date.now()) * 1000n;
  const calling = h.session.command(1, 9, new Uint8Array(0), { bound: 60_000 });
  const after = BigInt(Date.now()) * 1000n;
  const sent = lastSent(h.socket);
  assert.equal(sent.form, "request");
  const stamp = sent.form === "request" ? sent.envelope.stamp : -1n;
  assert.ok(
    before <= stamp && stamp <= after,
    `stamp ${stamp} is not between ${before} and ${after}`,
  );
  h.session.close();
  await assert.rejects(calling, isFailure("down"));
});

Deno.test("a discard as the first message, before attached, rejects connect with unexpected-form", async () => {
  const h = start();
  const socket = h.sockets[0];
  socket.open(SUBPROTOCOL);
  // An `Init` publish, which carries no payload, with one byte too many: the
  // codec discards it.
  const init = encode(publish(SIGNAL, 1n, { provenance: "init" }));
  const message = new Uint8Array(init.length + 1);
  message.set(init);
  socket.deliver(message);
  await assert.rejects(
    h.pending,
    (e: unknown) => e instanceof ProtocolError && e.cause === "unexpected-form",
  );
  assert.deepEqual(socket.closes, [{}]);
});

Deno.test("unsubscribe after the session ended sends nothing", async () => {
  const h = await attached();
  await subscribed(h, SIGNAL);
  h.socket.serverClose(1001);
  const sent = h.socket.sent.length;
  assert.doesNotThrow(() => h.session.unsubscribe(SIGNAL));
  assert.equal(h.socket.sent.length, sent);
});

Deno.test("a second close, or a close after a violation, sends no second close", async () => {
  const h = await attached();
  h.session.close();
  h.session.close();
  assert.deepEqual(h.socket.closes, [{ code: 1000 }]);

  const v = await attached();
  v.socket.deliver("hello");
  v.session.close();
  assert.deepEqual(v.socket.closes, [{}]);
});

Deno.test("the waiting queue is per kind: a read of a fixed and a subscribe of a signal with the same numbers are answered separately", async () => {
  const h = await attached();
  const fixed: Target = { kind: Kind.Fixed, iface: 1, ord: 5 };
  const signal: Target = { kind: Kind.Signal, iface: 1, ord: 5 };
  const reading = h.session.read(fixed);
  const subscribing = h.session.subscribe(signal);
  h.socket.deliver(accepted(signal));
  h.socket.deliver(live(fixed, 0n, [0x0f]));
  assert.deepEqual(h.notes, []);
  await subscribing;
  assert.deepEqual((await reading).payload, Uint8Array.from([0x0f]));
  assert.equal(h.session.sample(1, 5), undefined);
});

Deno.test("the end of the session clears the held samples", async () => {
  const h = await attached();
  await subscribed(h, SIGNAL);
  h.socket.deliver(live(SIGNAL, 1n, [1]));
  assert.equal(h.session.sample(1, 2)?.envelope.seq, 1n);
  h.socket.serverClose(1001);
  assert.equal(h.session.sample(1, 2), undefined);
});

Deno.test("the encoding option sets the attach's encoding tag", () => {
  for (const [encoding, tag] of [["flatbuffers", 1], ["podbuf", 3]] as const) {
    const h = start("veh.cabin", { encoding });
    h.sockets[0].open(SUBPROTOCOL);
    const sent = lastSent(h.sockets[0]);
    assert.equal(sent.form === "attach" && sent.encoding, tag, encoding);
    h.sockets[0].serverClose(1000);
    h.pending.catch(() => {});
  }
});

Deno.test("an invalid interface number or ordinal raises RangeError before the ended-session check", async () => {
  const h = await attached();
  h.session.close();
  h.socket.serverClose(1000);
  await h.session.closed;
  const bad: Target = { kind: Kind.Signal, iface: 0, ord: 2 };
  await assert.rejects(h.session.subscribe(bad), RangeError);
  await assert.rejects(h.session.read(bad), RangeError);
  assert.throws(() => h.session.unsubscribe(bad), RangeError);
  // A valid target after the end keeps its behaviour.
  await assert.rejects(h.session.subscribe(SIGNAL), isFailure("down"));
  assert.doesNotThrow(() => h.session.unsubscribe(SIGNAL));
});

Deno.test("an interface number or an ordinal outside 1 to 4294967295 is a RangeError and sends nothing", async () => {
  const h = await attached();
  const sent = h.socket.sent.length;
  const bad: Target[] = [
    { kind: Kind.Signal, iface: 0, ord: 2 },
    { kind: Kind.Signal, iface: 1, ord: 2.5 },
    { kind: Kind.Signal, iface: -1, ord: 2 },
    { kind: Kind.Signal, iface: 1, ord: 4_294_967_296 },
    { kind: Kind.Signal, iface: Number.NaN, ord: 2 },
  ];
  for (const t of bad) {
    await assert.rejects(h.session.subscribe(t), RangeError);
    await assert.rejects(h.session.read(t), RangeError);
    assert.throws(() => h.session.unsubscribe(t), RangeError);
    await assert.rejects(
      h.session.command(t.iface, t.ord, new Uint8Array(0), { bound: 1000 }),
      RangeError,
    );
    await assert.rejects(
      h.session.query(t.iface, t.ord, new Uint8Array(0), { bound: 1000 }),
      RangeError,
    );
  }
  assert.equal(h.socket.sent.length, sent);
  // The largest numbers are accepted.
  const reading = h.session.read({
    kind: Kind.Fixed,
    iface: 4_294_967_295,
    ord: 4_294_967_295,
  });
  assert.equal(h.socket.sent.length, sent + 1);
  h.session.close();
  await assert.rejects(reading, isFailure("down"));
});

/** A `live` publish whose payload is `length` zero bytes. */
function liveOf(target: Target, seq: bigint, length: number): Frame {
  return publish(target, seq, {
    provenance: "live",
    payload: new Uint8Array(length),
  });
}

/**
 * The generated table of an interface whose signal `2` and event `3` are
 * raised to 4,096 bytes.
 */
const RAISED = {
  iface: 1,
  wide: { iface: 1, ord: 2, kind: "signal", limit: 4096 },
  narrow: { iface: 1, ord: 4, kind: "signal" },
  burst: { iface: 1, ord: 3, kind: "event", limit: 4096 },
} as const;

Deno.test("a publish above the default ceiling of a signal is delivered invalid with detected corrupt and becomes the held sample", async () => {
  const h = await attached();
  await subscribed(h, SIGNAL);
  h.socket.deliver(liveOf(SIGNAL, 7n, 3_841));
  const invalid: Sample = {
    provenance: "invalid",
    envelope: { stamp: 107n, seq: 7n },
    payload: null,
    lastGood: null,
    detected: "corrupt",
  };
  assert.deepEqual(h.publishes, [{ target: SIGNAL, sample: invalid }]);
  assert.deepEqual(h.session.sample(1, 2), invalid);
  assert.deepEqual(h.notes, []);
  // A later publish within the limit returns the signal to live.
  h.socket.deliver(liveOf(SIGNAL, 8n, 3_840));
  assert.equal(h.publishes[1].sample.provenance, "live");
  assert.equal(h.publishes[1].sample.payload?.length, 3_840);
  assert.equal(h.publishes[1].sample.detected, undefined);
});

Deno.test("a publish on a member the generated tables raise is live up to the raised limit and detected corrupt above it", async () => {
  const h = await attachedWith({ interfaces: [RAISED] });
  await subscribed(h, SIGNAL);
  h.socket.deliver(liveOf(SIGNAL, 1n, 4_096));
  h.socket.deliver(liveOf(SIGNAL, 2n, 4_097));
  assert.deepEqual(
    h.publishes.map((p) => [p.sample.provenance, p.sample.detected]),
    [["live", undefined], ["invalid", "corrupt"]],
  );
  assert.equal(h.publishes[0].sample.payload?.length, 4_096);
  // A member the tables do not raise keeps the default ceiling of its kind.
  const narrow: Target = { kind: Kind.Signal, iface: 1, ord: 4 };
  await subscribed(h, narrow);
  h.socket.deliver(liveOf(narrow, 1n, 3_841));
  assert.deepEqual(h.publishes[2].sample.detected, "corrupt");
  assert.deepEqual(h.notes, []);
});

Deno.test("a signal raised to 65,280 bytes is live at 47,000 and at 65,280 bytes and detected corrupt at 65,281", async () => {
  const h = await attachedWith({
    interfaces: [{
      iface: 1,
      big: { iface: 1, ord: 2, kind: "signal", limit: 65_280 },
    }],
  });
  await subscribed(h, SIGNAL);
  h.socket.deliver(liveOf(SIGNAL, 1n, 47_000));
  h.socket.deliver(liveOf(SIGNAL, 2n, 65_280));
  h.socket.deliver(liveOf(SIGNAL, 3n, 65_281));
  assert.deepEqual(
    h.publishes.map((p) => [p.sample.provenance, p.sample.detected]),
    [["live", undefined], ["live", undefined], ["invalid", "corrupt"]],
  );
  assert.equal(h.publishes[0].sample.payload?.length, 47_000);
  assert.equal(h.publishes[1].sample.payload?.length, 65_280);
  assert.deepEqual(h.notes, []);
});

Deno.test("an event raised to 65,280 bytes is delivered at 65,280 bytes and detected corrupt at 65,281", async () => {
  const h = await attachedWith({
    interfaces: [{
      iface: 1,
      big: { iface: 1, ord: 3, kind: "event", limit: 65_280 },
    }],
  });
  await subscribed(h, EVENT);
  for (const [seq, length] of [[1n, 65_280], [2n, 65_281]] as const) {
    h.socket.deliver({
      form: "occurrence",
      target: EVENT,
      envelope: { stamp: 201n, seq },
      payload: new Uint8Array(length),
    });
  }
  assert.equal(h.occurrences.length, 2);
  assert.equal(h.occurrences[0].detected, undefined);
  assert.equal(h.occurrences[1].detected, "corrupt");
});

Deno.test("the limit of a raised member is keyed by its kind: a read of a fixed with the same numbers keeps the fixed ceiling", async () => {
  const h = await attachedWith({ interfaces: [RAISED] });
  const fixed: Target = { kind: Kind.Fixed, iface: 1, ord: 2 };
  const reading = h.session.read(fixed);
  h.socket.deliver(liveOf(fixed, 0n, 65_280));
  assert.equal((await reading).payload?.length, 65_280);
});

Deno.test("a limit above 65,280 is held only for a fixed: a signal with such a limit stays live up to it", async () => {
  const h = await attachedWith({
    interfaces: [{
      iface: 1,
      big: { iface: 1, ord: 2, kind: "signal", limit: 70_000 },
    }],
  });
  await subscribed(h, SIGNAL);
  h.socket.deliver(liveOf(SIGNAL, 1n, 65_281));
  assert.equal(h.publishes[0].sample.provenance, "live");
  assert.equal(h.publishes[0].sample.payload?.length, 65_281);
  assert.equal(h.publishes[0].sample.detected, undefined);
});

Deno.test("a limit above 65,280 is held only for a fixed: an event with such a limit is delivered up to it", async () => {
  const h = await attachedWith({
    interfaces: [{
      iface: 1,
      big: { iface: 1, ord: 3, kind: "event", limit: 70_000 },
    }],
  });
  await subscribed(h, EVENT);
  h.socket.deliver({
    form: "occurrence",
    target: EVENT,
    envelope: { stamp: 201n, seq: 1n },
    payload: new Uint8Array(65_281),
  });
  assert.equal(h.occurrences.length, 1);
  assert.equal(h.occurrences[0].payload.length, 65_281);
  assert.equal(h.occurrences[0].detected, undefined);
});

for (const kind of ["command", "query"] as const) {
  Deno.test(`a limit above 65,280 is held only for a fixed: the arguments of a ${kind} are accepted up to it`, async () => {
    const h = await attachedWith({
      interfaces: [{
        iface: 1,
        big: { iface: 1, ord: 5, kind, limit: 70_000 },
      }],
    });
    const call = h.session[kind](1, 5, new Uint8Array(65_281), { bound: 1000 });
    const sent = h.socket.sent.length;
    assert.ok(sent > 1, "the arguments are sent, as more than one message");
    h.socket.serverClose(1000);
    await assert.rejects(call, isFailure("down"));
  });
}

Deno.test("an occurrence above the default ceiling of an event is delivered empty with detected corrupt", async () => {
  const h = await attached();
  await subscribed(h, EVENT);
  h.socket.deliver({
    form: "occurrence",
    target: EVENT,
    envelope: { stamp: 201n, seq: 1n },
    payload: new Uint8Array(3_841),
  });
  h.socket.deliver(occurrence(EVENT, 2n, [1]));
  assert.deepEqual(h.occurrences, [
    {
      iface: 1,
      ord: 3,
      envelope: { stamp: 201n, seq: 1n },
      payload: new Uint8Array(),
      detected: "corrupt",
    },
    {
      iface: 1,
      ord: 3,
      envelope: { stamp: 202n, seq: 2n },
      payload: Uint8Array.from([1]),
    },
  ]);
  // The refused occurrence counts in the sequence: no loss is recorded.
  assert.deepEqual(h.notes, []);
});

Deno.test("an occurrence of exactly the default ceiling of an event is delivered with its payload", async () => {
  const h = await attached();
  await subscribed(h, EVENT);
  h.socket.deliver({
    form: "occurrence",
    target: EVENT,
    envelope: { stamp: 201n, seq: 1n },
    payload: new Uint8Array(3_840),
  });
  assert.equal(h.occurrences[0].payload.length, 3_840);
  assert.equal(h.occurrences[0].detected, undefined);
});

Deno.test("an occurrence on an event the generated tables raise is delivered up to the raised limit and detected corrupt above it", async () => {
  const h = await attachedWith({ interfaces: [RAISED] });
  await subscribed(h, EVENT);
  h.socket.deliver({
    form: "occurrence",
    target: EVENT,
    envelope: { stamp: 201n, seq: 1n },
    payload: new Uint8Array(4_096),
  });
  h.socket.deliver({
    form: "occurrence",
    target: EVENT,
    envelope: { stamp: 202n, seq: 2n },
    payload: new Uint8Array(4_097),
  });
  assert.deepEqual(
    h.occurrences.map((o) => [o.payload.length, o.detected]),
    [[4_096, undefined], [0, "corrupt"]],
  );
  assert.deepEqual(h.notes, []);
});

Deno.test("a read of a fixed above the default ceiling of a fixed resolves invalid", async () => {
  const h = await attached();
  const reading = h.session.read(FIXED);
  const frame = liveOf(FIXED, 0n, 65_281);
  h.socket.deliver(frame);
  assert.deepEqual(await reading, invalidSample(frame));
  assert.deepEqual(h.publishes, []);
  assertNotes(h.notes, [
    { note: "discarded", reason: "over-limit", frame },
  ]);
});

Deno.test("a read of a signal answered by a publish above its limit resolves invalid, and a subscribed signal holds the invalid sample", async () => {
  const h = await attached();
  await subscribed(h, SIGNAL);
  const reading = h.session.read(SIGNAL);
  const frame = liveOf(SIGNAL, 3n, 3_841);
  h.socket.deliver(frame);
  assert.deepEqual(await reading, invalidSample(frame));
  assert.equal(h.session.sample(1, 2)?.detected, "corrupt");
  assert.equal(h.publishes.length, 1);
});

/**
 * The generated table of an interface whose signal `2` and event `3` are
 * lowered to 100 bytes, below the default ceiling of their kind.
 */
const LOWERED = {
  iface: 1,
  narrow: { iface: 1, ord: 2, kind: "signal", limit: 100 },
  trickle: { iface: 1, ord: 3, kind: "event", limit: 100 },
} as const;

Deno.test("a publish on a signal the generated tables lower is live up to the lowered limit and detected corrupt above it", async () => {
  const h = await attachedWith({ interfaces: [LOWERED] });
  await subscribed(h, SIGNAL);
  h.socket.deliver(liveOf(SIGNAL, 1n, 100));
  h.socket.deliver(liveOf(SIGNAL, 2n, 101));
  assert.deepEqual(
    h.publishes.map((p) => [p.sample.provenance, p.sample.detected]),
    [["live", undefined], ["invalid", "corrupt"]],
  );
  assert.equal(h.publishes[0].sample.payload?.length, 100);
  assert.deepEqual(h.notes, []);
});

Deno.test("a read of a signal the generated tables lower resolves invalid above the lowered limit", async () => {
  const h = await attachedWith({ interfaces: [LOWERED] });
  const reading = h.session.read(SIGNAL);
  const frame = liveOf(SIGNAL, 1n, 101);
  h.socket.deliver(frame);
  assert.deepEqual(await reading, invalidSample(frame));
});

Deno.test("an occurrence on an event the generated tables lower is delivered up to the lowered limit and detected corrupt above it", async () => {
  const h = await attachedWith({ interfaces: [LOWERED] });
  await subscribed(h, EVENT);
  h.socket.deliver({
    form: "occurrence",
    target: EVENT,
    envelope: { stamp: 201n, seq: 1n },
    payload: new Uint8Array(100),
  });
  h.socket.deliver({
    form: "occurrence",
    target: EVENT,
    envelope: { stamp: 202n, seq: 2n },
    payload: new Uint8Array(101),
  });
  assert.deepEqual(
    h.occurrences.map((o) => [o.payload.length, o.detected]),
    [[100, undefined], [0, "corrupt"]],
  );
  assert.deepEqual(h.notes, []);
});

/**
 * Returns `promise` with a rejection handler attached, so that a test that
 * fails on an assertion before it awaits the promise reports that assertion
 * and does not end the test file with an uncaught rejection.
 */
function handled<T>(promise: Promise<T>): Promise<T> {
  promise.catch(() => {});
  return promise;
}

/** Each byte array of `value` as its length and first bytes. */
function brief(value: unknown): unknown {
  if (value instanceof Uint8Array) {
    const first = [...value.subarray(0, 8)]
      .map((b) => b.toString(16).padStart(2, "0")).join("");
    return `${value.length} bytes ${first}`;
  }
  if (Array.isArray(value)) return value.map(brief);
  if (value !== null && typeof value === "object") {
    return Object.fromEntries(
      Object.entries(value).map(([k, v]) => [k, brief(v)]),
    );
  }
  return value;
}

/**
 * Asserts that `actual` equals `expected` exactly; a difference is reported
 * with each payload shortened, because the diff of a payload of thousands of
 * bytes takes seconds to print.
 */
function assertNotes(actual: Note[], expected: Note[]): void {
  assert.deepEqual(brief(actual), brief(expected));
  assert.ok(isDeepStrictEqual(actual, expected), "the payload bytes differ");
}

/** Asserts that `actual` holds the bytes of `expected`. */
function assertBytes(
  actual: Uint8Array | null | undefined,
  expected: Uint8Array,
): void {
  assert.ok(actual, "no payload");
  assert.equal(actual.length, expected.length, "the payload length");
  assert.equal(
    actual.findIndex((b, i) => b !== expected[i]),
    -1,
    "the first byte that differs",
  );
}

/** The envelope of every `block` the vectors and these tests carry. */
const BLOCK_ENVELOPE = { stamp: 0x0123456789ABn, seq: 0n };

/** The `block` frames of `payload` for `target`, in order. */
function blocksOf(
  target: Target,
  payload: Uint8Array,
  envelope = BLOCK_ENVELOPE,
): Frame[] {
  const count = Math.ceil(payload.length / BLOCK_BYTES);
  return Array.from({ length: count }, (_, index): Frame => ({
    form: "block",
    target,
    envelope,
    total: payload.length,
    index,
    payload: payload.subarray(BLOCK_BYTES * index, BLOCK_BYTES * (index + 1)),
  }));
}

/** The `publish` the session builds from the blocks of `payload`. */
function reassembled(target: Target, payload: Uint8Array): Frame {
  return {
    form: "publish",
    target,
    envelope: BLOCK_ENVELOPE,
    state: { provenance: "live", payload },
  };
}

function deliverAll(socket: FakeSocket, list: Frame[]): void {
  for (const frame of list) socket.deliver(frame);
}

/**
 * The generated table of an interface whose `fixed` at ordinal 5 is lowered
 * to 20,000 bytes.
 */
const BIG = {
  iface: 1,
  blob: { iface: 1, ord: 5, kind: "fixed", limit: 20000 },
} as const;

function overLimit(frame: Frame): Note {
  return { note: "discarded", reason: "over-limit", frame };
}

Deno.test("a read of a fixed is settled by the shared block-first and block-last messages", async () => {
  const h = await attached();
  const reading = handled(h.session.read(FIXED));
  h.socket.deliver(blockMessage(4098, 0, pattern(4096)));
  h.socket.deliver(BLOCK_LAST);
  assert.deepEqual(h.notes, []);
  const sample = await reading;
  assert.equal(sample.provenance, "live");
  assert.deepEqual(sample.envelope, BLOCK_ENVELOPE);
  assert.ok(sample.payload);
  assert.equal(sample.payload.length, 4098);
  assert.deepEqual(
    sample.payload,
    concat(pattern(4096), Uint8Array.of(0xab, 0xcd)),
  );
  assert.equal(
    await sha256(sample.payload),
    "8830a559eb9dfd3795c81b96aaa42875e12ce7fb6348fccf47757b55cfefc7fe",
  );
  assert.deepEqual(h.publishes, []);
});

Deno.test("a read of a 65,280-byte fixed is settled by its 16 blocks", async () => {
  const h = await attached();
  const reading = handled(h.session.read(FIXED));
  const data = pattern(65_280);
  const parts = blocksOf(FIXED, data);
  assert.equal(parts.length, 16);
  deliverAll(h.socket, parts);
  assert.deepEqual(h.notes, []);
  assertBytes((await reading).payload, data);
});

Deno.test("frames of other forms between two blocks are applied and the payload is still delivered", async () => {
  const h = await attached();
  await subscribed(h, EVENT);
  const fixed6: Target = { kind: Kind.Fixed, iface: 1, ord: 6 };
  const fixed7: Target = { kind: Kind.Fixed, iface: 1, ord: 7 };
  // The numbers of the `fixed` being reassembled, under another kind.
  const signal: Target = { kind: Kind.Signal, iface: 1, ord: 5 };
  const reading = handled(h.session.read(FIXED));
  const reading6 = handled(h.session.read(fixed6));
  const reading7 = handled(h.session.read(fixed7));
  const subscribing = handled(h.session.subscribe(signal));
  const calling = handled(
    h.session.command(1, 9, Uint8Array.of(1), { bound: 60_000 }),
  );
  const data = pattern(4098);
  const [first, last] = blocksOf(FIXED, data);
  h.socket.deliver(first);
  h.socket.deliver(occurrence(EVENT, 1n, [1]));
  h.socket.deliver(live(fixed6, 0n, [6]));
  h.socket.deliver(refusedAnswer(fixed7));
  h.socket.deliver(accepted(signal));
  h.socket.deliver(live(signal, 1n, [2]));
  h.socket.deliver({
    form: "response",
    target: { kind: Kind.Command, iface: 1, ord: 9 },
    envelope: { stamp: 500n, seq: 1n },
    correlation: 1n,
    outcome: { outcome: "accepted" },
  });
  assert.deepEqual(h.socket.closes, []);
  assert.deepEqual(h.notes, []);
  assert.deepEqual(h.occurrences.map((o) => o.payload), [Uint8Array.of(1)]);
  assert.deepEqual((await reading6).payload, Uint8Array.of(6));
  await assert.rejects(reading7, unknownInteraction);
  await subscribing;
  assert.deepEqual(h.session.sample(1, 5)?.payload, Uint8Array.of(2));
  await calling;
  h.socket.deliver(last);
  assert.deepEqual(h.notes, []);
  assertBytes((await reading).payload, data);
});

Deno.test("a frame the codec discards between two blocks is recorded and the payload is still delivered", async () => {
  const h = await attached();
  const reading = handled(h.session.read(FIXED));
  const data = pattern(4098);
  const [first, last] = blocksOf(FIXED, data);
  h.socket.deliver(first);
  // An `Init` publish of the same `fixed`, which carries no payload, with
  // one byte too many.
  h.socket.deliver(
    concat(
      encode(publish(FIXED, 0n, { provenance: "init" })),
      Uint8Array.of(0xee),
    ),
  );
  h.socket.deliver(last);
  assert.deepEqual(h.notes, [{
    note: "discarded",
    reason: "unexpected-payload",
  }]);
  assertBytes((await reading).payload, data);
});

Deno.test("a total above the lowered limit of a fixed resolves the read invalid before any copy and the session goes on", async () => {
  const h = await attachedWith({ interfaces: [BIG] });
  const first = handled(h.session.read(FIXED));
  const second = handled(h.session.read(FIXED));
  const over = blocksOf(FIXED, pattern(20_001));
  assert.equal(over.length, 5);
  h.socket.deliver(over[0]);
  assertNotes(h.notes, [overLimit(over[0])]);
  assert.deepEqual(await first, invalidSample(over[0]));
  assert.deepEqual(await second, invalidSample(over[0]));
  // A read sent while the refused payload is skipped waits for the next
  // payload: the skipped blocks settle nothing and record nothing.
  let settled = false;
  const third = handled(h.session.read(FIXED));
  third.then(() => settled = true, () => settled = true);
  deliverAll(h.socket, over.slice(1));
  await Promise.resolve();
  assert.equal(settled, false);
  assertNotes(h.notes, [overLimit(over[0])]);
  h.socket.deliver(live(FIXED, 0n, [1, 2, 3]));
  assert.deepEqual((await third).payload, Uint8Array.of(1, 2, 3));
  const fourth = handled(h.session.read(FIXED));
  const data = pattern(20_000);
  deliverAll(h.socket, blocksOf(FIXED, data));
  assertBytes((await fourth).payload, data);
  assertNotes(h.notes, [overLimit(over[0])]);
  assert.deepEqual(h.socket.closes, []);
});

Deno.test("a whole publish of a fixed above its lowered limit resolves the read invalid and records over-limit", async () => {
  const h = await attachedWith({ interfaces: [BIG] });
  const reading = handled(h.session.read(FIXED));
  const frame = liveOf(FIXED, 0n, 20_001);
  h.socket.deliver(frame);
  assertNotes(h.notes, [overLimit(frame)]);
  assert.deepEqual(await reading, invalidSample(frame));
  // With no read waiting: over-limit again, and no not-subscribed note.
  h.socket.deliver(frame);
  assertNotes(h.notes, [overLimit(frame), overLimit(frame)]);
});

Deno.test("on a frame version 1 session a whole publish of a fixed above its lowered limit is over-limit too", async () => {
  const h = start("veh.cabin", { interfaces: [BIG] });
  const socket = h.sockets[0];
  socket.open(SUBPROTOCOL_V1);
  socket.deliver({ form: "attached", outcome: { outcome: "accepted" } });
  const session = await h.pending;
  const reading = handled(session.read(FIXED));
  const frame = liveOf(FIXED, 0n, 20_001);
  socket.deliver(frame);
  assertNotes(h.notes, [overLimit(frame)]);
  assert.deepEqual(await reading, invalidSample(frame));
});

Deno.test("a total above the default ceiling of a fixed is over-limit without tables", async () => {
  const h = await attached();
  const over = blocksOf(FIXED, new Uint8Array(65_281));
  assert.equal(over.length, 16);
  deliverAll(h.socket, over);
  assertNotes(h.notes, [overLimit(over[0])]);
  assert.deepEqual(h.socket.closes, []);
});

Deno.test("a fixed above a hand-written limit gets the same report whole and in blocks", async () => {
  const cases: [number, number][] = [[100_000, 70_000], [NaN, 5_000]];
  for (const [limit, length] of cases) {
    const table = {
      iface: 1,
      blob: { iface: 1, ord: 5, kind: "fixed", limit },
    } as const;
    const h = await attachedWith({ interfaces: [table] });
    const whole = handled(h.session.read(FIXED));
    const frame = liveOf(FIXED, 0n, length);
    h.socket.deliver(frame);
    assert.deepEqual(await whole, invalidSample(frame), `limit ${limit}`);
    const split = handled(h.session.read(FIXED));
    const parts = blocksOf(FIXED, new Uint8Array(length));
    deliverAll(h.socket, parts);
    assert.deepEqual(await split, invalidSample(parts[0]), `limit ${limit}`);
    assertNotes(h.notes, [overLimit(frame), overLimit(parts[0])]);
  }
});

Deno.test("each block sequence error ends the session as block-sequence", async () => {
  const data = pattern(8193);
  const b = blocksOf(FIXED, data);
  const at = (iface: number, ord: number): Target => ({
    kind: Kind.Fixed,
    iface,
    ord,
  });
  const cases: [string, Frame[]][] = [
    ["a missing block", [b[0], b[2]]],
    ["a repeated block", [b[0], b[1], b[1]]],
    ["a reordered block", [b[0], b[2], b[1]]],
    ["an index above 0 with none in progress", [b[1]]],
    ["two payloads interleaved", [b[0], blocksOf(at(1, 6), data)[0]]],
    ["an index 0 of the same payload again", [b[0], b[0]]],
    ["another interface", [b[0], blocksOf(at(2, 5), data)[1]]],
    ["another ordinal", [b[0], blocksOf(at(1, 6), data)[1]]],
    [
      "another stamp",
      [b[0], blocksOf(FIXED, data, { stamp: 1n, seq: 0n })[1]],
    ],
    [
      "another seq",
      [b[0], blocksOf(FIXED, data, { stamp: 0x0123456789ABn, seq: 1n })[1]],
    ],
    ["another total", [b[0], blocksOf(FIXED, pattern(8194))[1]]],
    ["a whole publish of the fixed in progress", [b[0], live(FIXED, 0n, [1])]],
    ["an answer of the fixed in progress", [b[0], refusedAnswer(FIXED)]],
  ];
  for (const [name, sequence] of cases) {
    const h = await attached();
    const downs = [h.session.read(FIXED), h.session.read(FIXED)].map((r) =>
      assert.rejects(r, isFailure("down"), name)
    );
    deliverAll(h.socket, sequence);
    assert.deepEqual(h.socket.closes, [{}], name);
    assert.deepEqual(
      h.notes,
      [{ note: "violation", violation: "block-sequence" }],
      name,
    );
    await Promise.all(downs);
    h.socket.serverClose(1006);
    assert.deepEqual(await h.session.closed, {
      code: 1006,
      reason: "",
      violation: "block-sequence",
    }, name);
  }
});

Deno.test("a block the codec refuses ends the session as bad-block", async () => {
  const lastLong = blockViolations().find((v) => v.id === "bad-last-long");
  assert.ok(lastLong);
  const h = await attached();
  const down = assert.rejects(h.session.read(FIXED), isFailure("down"));
  h.socket.deliver(lastLong.message);
  assert.deepEqual(h.socket.closes, [{}]);
  assert.deepEqual(h.notes, [{ note: "violation", violation: "bad-block" }]);
  await down;
});

Deno.test("a read waiting on a payload in progress rejects with down when the session ends", async () => {
  const h = await attached();
  const down = assert.rejects(h.session.read(FIXED), isFailure("down"));
  const parts = blocksOf(FIXED, pattern(8193));
  h.socket.deliver(parts[0]);
  assert.deepEqual(h.notes, []);
  h.socket.serverClose(1006);
  await down;
  deliverAll(h.socket, parts.slice(1));
  assert.deepEqual(h.notes, []);
});

Deno.test("a read sent while a payload is collected waits for the next payload", async () => {
  const h = await attached();
  const first = handled(h.session.read(FIXED));
  const data = pattern(8193);
  const parts = blocksOf(FIXED, data);
  h.socket.deliver(parts[0]);
  let settled = false;
  const second = handled(h.session.read(FIXED));
  second.then(() => settled = true, () => settled = true);
  deliverAll(h.socket, parts.slice(1));
  assertBytes((await first).payload, data);
  await Promise.resolve();
  assert.equal(settled, false);
  assert.deepEqual(h.notes, []);
  // The provider's answer to the second read settles it and records nothing.
  const next = pattern(5000);
  deliverAll(h.socket, blocksOf(FIXED, next));
  assertBytes((await second).payload, next);
  assert.deepEqual(h.notes, []);
  assert.deepEqual(h.socket.closes, []);
});

Deno.test("a read of a fixed is settled by the shared block-one message, a payload of one block", async () => {
  const h = await attached();
  const reading = handled(h.session.read(FIXED));
  h.socket.deliver(BLOCK_ONE);
  assert.deepEqual(h.notes, []);
  const sample = await reading;
  assert.equal(sample.provenance, "live");
  assert.deepEqual(sample.envelope, BLOCK_ENVELOPE);
  assert.deepEqual(sample.payload, Uint8Array.of(0xab));
  assert.deepEqual(h.socket.closes, []);
});

Deno.test("a payload of one block above the lowered limit of a fixed resolves the read invalid and records over-limit", async () => {
  const table = {
    iface: 1,
    blob: { iface: 1, ord: 5, kind: "fixed", limit: 100 },
  } as const;
  const h = await attachedWith({ interfaces: [table] });
  const reading = handled(h.session.read(FIXED));
  const parts = blocksOf(FIXED, pattern(101));
  assert.equal(parts.length, 1);
  h.socket.deliver(parts[0]);
  assert.deepEqual(await reading, invalidSample(parts[0]));
  assertNotes(h.notes, [overLimit(parts[0])]);
  assert.deepEqual(h.socket.closes, []);
});

Deno.test("blocks delivered after close are ignored", async () => {
  const h = await attached();
  const down = assert.rejects(h.session.read(FIXED), isFailure("down"));
  h.session.close();
  await down;
  deliverAll(h.socket, blocksOf(FIXED, pattern(8193)));
  h.socket.deliver(BLOCK_LAST);
  assert.deepEqual(h.notes, []);
  assert.deepEqual(h.socket.closes, [{ code: 1000 }]);
});

Deno.test("two reads of one fixed are settled by the first payload and the second is discarded not-subscribed", async () => {
  const h = await attached();
  const first = handled(h.session.read(FIXED));
  const second = handled(h.session.read(FIXED));
  const data = pattern(5000);
  deliverAll(h.socket, blocksOf(FIXED, data));
  assert.deepEqual(h.notes, []);
  assertBytes((await first).payload, data);
  assertBytes((await second).payload, data);
  // The provider's answer to the second read.
  deliverAll(h.socket, blocksOf(FIXED, data));
  assertNotes(h.notes, [{
    note: "discarded",
    reason: "not-subscribed",
    frame: reassembled(FIXED, data),
  }]);
  assert.deepEqual(h.socket.closes, []);
});

Deno.test("a block payload no read waits for is reassembled and discarded not-subscribed", async () => {
  const h = await attached();
  const data = pattern(5000);
  deliverAll(h.socket, blocksOf(FIXED, data));
  assertNotes(h.notes, [{
    note: "discarded",
    reason: "not-subscribed",
    frame: reassembled(FIXED, data),
  }]);
  // Ordinal 2 is a signal the tables raise to 4,096 bytes; the `fixed` with
  // the same numbers keeps the limit of a `fixed`.
  const r = await attachedWith({ interfaces: [RAISED] });
  const fixed2: Target = { kind: Kind.Fixed, iface: 1, ord: 2 };
  const wide = new Uint8Array(5000).fill(7);
  deliverAll(r.socket, blocksOf(fixed2, wide));
  assertNotes(r.notes, [{
    note: "discarded",
    reason: "not-subscribed",
    frame: reassembled(fixed2, wide),
  }]);
});

Deno.test("a publish of a signal above its limit keeps its report and records no over-limit note", async () => {
  const h = await attached();
  const reading = handled(h.session.read(SIGNAL));
  const frame = liveOf(SIGNAL, 1n, 3_841);
  h.socket.deliver(frame);
  assert.deepEqual(await reading, invalidSample(frame));
  assert.deepEqual(h.notes, []);
  // With no read waiting and no subscription: not-subscribed, as before.
  const unsolicited = liveOf(SIGNAL, 2n, 3_841);
  h.socket.deliver(unsolicited);
  assertNotes(h.notes, [{
    note: "discarded",
    reason: "not-subscribed",
    frame: unsolicited,
  }]);
});

Deno.test("upload_preflight_rejects_both_operations_with_the_same_error_and_sends_nothing", async () => {
  for (const query of [false, true]) {
    for (
      const c of [
        {
          protocol: SUBPROTOCOL_V1,
          iface: 1,
          ord: 11,
          bound: 20,
          args: 0,
          failure: "unsupported",
        },
        {
          protocol: SUBPROTOCOL,
          iface: 1,
          ord: 11,
          bound: 20,
          args: 0,
          failure: "unsupported",
        },
        ...[0, -1, 0.5, 4294967296, NaN, Infinity].flatMap((number) => [
          {
            protocol: SUBPROTOCOL_V3,
            iface: number,
            ord: 11,
            bound: 20,
            args: 0,
            failure: "range",
          },
          {
            protocol: SUBPROTOCOL_V3,
            iface: 1,
            ord: number,
            bound: 20,
            args: 0,
            failure: "range",
          },
        ]),
        ...[0, -1, NaN, Infinity, 2147483648].map((bound) => ({
          protocol: SUBPROTOCOL_V3,
          iface: 1,
          ord: 11,
          bound,
          args: 0,
          failure: "range",
        })),
        {
          protocol: SUBPROTOCOL_V3,
          iface: 1,
          ord: 11,
          bound: 20,
          args: 16129,
          failure: "corrupt",
        },
      ]
    ) {
      const { session, socket } = await attached(c.protocol);
      try {
        const call = query
          ? session.queryWithUpload(c.iface, c.ord, new Uint8Array(c.args), {
            bound: c.bound,
          })
          : session.commandStream(c.iface, c.ord, new Uint8Array(c.args), {
            bound: c.bound,
          });
        const promise = "reply" in call ? call.reply : call.accepted;
        const writer = call.upload.getWriter();
        void writer.closed.catch(() => {});
        let error: unknown;
        await assert.rejects(promise, (e) => {
          error = e;
          return c.failure === "range"
            ? e instanceof RangeError
            : e instanceof SessionError && e.failure.category === c.failure;
        });
        await assert.rejects(
          writer.write(new Uint8Array()),
          (e) => e === error,
        );
        assert.equal(socket.sent.length, 1);
      } finally {
        session.close();
      }
    }
  }
});

Deno.test("a refused signal retains lastGood and is published, then recovers", async () => {
  const calls: Uint8Array[] = [];
  const h = await attachedWith({
    checks: [{
      iface: 1,
      ord: 2,
      check: (bytes) => {
        calls.push(bytes);
        return bytes[0] === 9 ? { rule: "range" } : undefined;
      },
    }],
  });
  await subscribed(h, SIGNAL);
  h.socket.deliver(live(SIGNAL, 1n, [1]));
  const good = h.session.sample(1, 2)!;
  assert.strictEqual(good.lastGood, good.payload);
  h.socket.deliver(live(SIGNAL, 2n, [9]));
  const invalid: Sample = {
    provenance: "invalid",
    envelope: { stamp: 102n, seq: 2n },
    payload: null,
    lastGood: good.payload,
    detected: { rule: "range" },
  };
  assert.deepEqual(h.session.sample(1, 2), invalid);
  assert.strictEqual(h.session.sample(1, 2)!.lastGood, good.payload);
  assert.deepEqual(h.publishes[1], { target: SIGNAL, sample: invalid });
  h.socket.deliver(live(SIGNAL, 3n, [3]));
  const recovered = h.session.sample(1, 2)!;
  assert.equal(recovered.provenance, "live");
  assert.deepEqual(recovered.payload, Uint8Array.of(3));
  assert.strictEqual(recovered.lastGood, recovered.payload);
  assert.equal("detected" in recovered, false);
  assert.deepEqual(calls, [
    Uint8Array.of(1),
    Uint8Array.of(9),
    Uint8Array.of(3),
  ]);
  assert.deepEqual(h.notes, []);
});

Deno.test("reads of refused signals resolve invalid with lastGood only when held", async () => {
  for (const subscribe of [false, true]) {
    const h = await attachedWith({
      checks: [{
        iface: 1,
        ord: 2,
        check: (bytes) => bytes[0] === 9 ? { rule: "range" } : undefined,
      }],
    });
    if (subscribe) {
      await subscribed(h, SIGNAL);
      h.socket.deliver(live(SIGNAL, 1n, [1]));
    }
    const reading = h.session.read(SIGNAL);
    h.socket.deliver(live(SIGNAL, 2n, [9]));
    assert.deepEqual(await reading, {
      provenance: "invalid",
      envelope: { stamp: 102n, seq: 2n },
      payload: null,
      lastGood: subscribe ? Uint8Array.of(1) : null,
      detected: { rule: "range" },
    });
    assert.deepEqual(h.notes, []);
    if (!subscribe) {
      assert.equal(h.session.sample(1, 2), undefined);
      assert.deepEqual(h.publishes, []);
    }
  }
});

Deno.test("an over-limit signal read retains held lastGood without running its check", async () => {
  let calls = 0;
  const h = await attachedWith({
    checks: [{
      iface: 1,
      ord: 2,
      check: () => {
        calls++;
        return undefined;
      },
    }],
  });
  await subscribed(h, SIGNAL);
  h.socket.deliver(live(SIGNAL, 1n, [1]));
  const reading = h.session.read(SIGNAL);
  h.socket.deliver(liveOf(SIGNAL, 2n, 3841));
  const sample = await reading;
  assert.deepEqual(sample, {
    provenance: "invalid",
    envelope: { stamp: 102n, seq: 2n },
    payload: null,
    lastGood: Uint8Array.of(1),
    detected: "corrupt",
  });
  assert.strictEqual(sample, h.session.sample(1, 2));
  assert.equal(calls, 1);
  assert.deepEqual(h.notes, []);
});

Deno.test("Init clears lastGood after resubscribe and declared invalid retains it", async () => {
  let calls = 0;
  const h = await attachedWith({
    checks: [{
      iface: 1,
      ord: 2,
      check: () => {
        calls++;
        return undefined;
      },
    }],
  });
  await subscribed(h, SIGNAL);
  h.socket.deliver(live(SIGNAL, 1n, [1]));
  h.socket.deliver(publish(SIGNAL, 2n, { provenance: "invalid" }));
  assert.deepEqual(h.session.sample(1, 2), {
    provenance: "invalid",
    envelope: { stamp: 102n, seq: 2n },
    payload: null,
    lastGood: Uint8Array.of(1),
  });
  h.session.unsubscribe(SIGNAL);
  await subscribed(h, SIGNAL);
  h.socket.deliver(publish(SIGNAL, 0n, { provenance: "init" }));
  assert.deepEqual(h.session.sample(1, 2), {
    provenance: "init",
    envelope: { stamp: 100n, seq: 0n },
    payload: null,
    lastGood: null,
  });
  assert.equal(calls, 1);
});

Deno.test("an Init publish answering a read while a sample is held resolves with lastGood null", async () => {
  const h = await attached();
  await subscribed(h, SIGNAL);
  h.socket.deliver(live(SIGNAL, 3n, [1]));
  const reading = h.session.read(SIGNAL);
  h.socket.deliver(publish(SIGNAL, 0n, { provenance: "init" }));
  const sample = await reading;
  assert.equal(sample.provenance, "init");
  assert.equal(sample.lastGood, null);
  assert.deepEqual(h.session.sample(1, 2)?.lastGood, Uint8Array.of(1));
});

Deno.test("a check that unsubscribes the signal leaves nothing held and does not notify", async () => {
  const holder: { session?: Session } = {};
  const h = await attachedWith({
    checks: [{
      iface: 1,
      ord: 2,
      check: () => {
        holder.session!.unsubscribe(SIGNAL);
        return undefined;
      },
    }],
  });
  holder.session = h.session;
  await subscribed(h, SIGNAL);
  h.socket.deliver(live(SIGNAL, 1n, [1]));
  assert.equal(h.session.sample(1, 2), undefined);
  assert.deepEqual(h.publishes, []);
});

Deno.test("a check that unsubscribes during checkWith leaves nothing held", async () => {
  const h = await attached();
  await subscribed(h, SIGNAL);
  h.socket.deliver(live(SIGNAL, 1n, [1]));
  h.session.checkWith(1, 2, () => {
    h.session.unsubscribe(SIGNAL);
    return "corrupt";
  });
  assert.equal(h.session.sample(1, 2), undefined);
});

Deno.test("a check that closes the session rejects the read it answers with down", async () => {
  const h = await attached();
  h.session.checkWith(1, 2, () => {
    h.session.close();
    return undefined;
  });
  const reading = h.session.read(SIGNAL);
  h.socket.deliver(live(SIGNAL, 1n, [1]));
  await assert.rejects(reading, isFailure("down"));
});

Deno.test("a throwing signal check reports corrupt and the thrown error once", async () => {
  const error = new Error("check failed");
  const h = await attachedWith({
    checks: [{
      iface: 1,
      ord: 2,
      check: () => {
        throw error;
      },
    }],
  });
  await subscribed(h, SIGNAL);
  const reading = h.session.read(SIGNAL);
  h.socket.deliver(live(SIGNAL, 1n, [1]));
  assert.deepEqual(await reading, {
    provenance: "invalid",
    envelope: { stamp: 101n, seq: 1n },
    payload: null,
    lastGood: null,
    detected: "corrupt",
  });
  assert.deepEqual(h.notes, [{
    note: "check-failed",
    iface: 1,
    ord: 2,
    error,
  }]);
  assert.strictEqual((h.notes[0] as { error: unknown }).error, error);
});

Deno.test("checkWith rechecks held live bytes without publishing or changing sequence", async () => {
  const h = await attached();
  await subscribed(h, SIGNAL);
  h.socket.deliver(live(SIGNAL, 4n, [4]));
  const held = h.session.sample(1, 2)!;
  let calls = 0;
  h.session.checkWith(1, 2, (bytes) => {
    calls++;
    assert.strictEqual(bytes, held.payload);
    return undefined;
  });
  assert.strictEqual(h.session.sample(1, 2), held);
  assert.equal(calls, 1);
  h.session.checkWith(1, 2, () => ({ rule: "range" }));
  const invalid = h.session.sample(1, 2)!;
  assert.deepEqual(invalid, {
    provenance: "invalid",
    envelope: held.envelope,
    payload: null,
    lastGood: null,
    detected: { rule: "range" },
  });
  assert.strictEqual(invalid.envelope, held.envelope);
  assert.equal(h.publishes.length, 1);
  h.socket.deliver(live(SIGNAL, 4n, [4]));
  assert.strictEqual(h.session.sample(1, 2), invalid);
  assert.equal(h.publishes.length, 1);
  h.socket.deliver(live(SIGNAL, 5n, [5]));
  assert.equal(h.session.sample(1, 2)!.envelope.seq, 5n);
  assert.deepEqual(h.session.sample(1, 2)!.detected, { rule: "range" });
  assert.equal(h.publishes.length, 2);
  assert.deepEqual(h.notes, []);
});

Deno.test("checkWith counts a thrown recheck as corrupt and does not check invalid samples", async () => {
  const h = await attached();
  await subscribed(h, SIGNAL);
  h.socket.deliver(live(SIGNAL, 1n, [1]));
  const error = new Error("recheck failed");
  h.session.checkWith(1, 2, () => {
    throw error;
  });
  assert.equal(h.session.sample(1, 2)!.detected, "corrupt");
  assert.equal(h.session.sample(1, 2)!.lastGood, null);
  assert.deepEqual(h.notes, [{
    note: "check-failed",
    iface: 1,
    ord: 2,
    error,
  }]);
  let calls = 0;
  h.session.checkWith(1, 2, () => {
    calls++;
    return undefined;
  });
  assert.equal(calls, 0);
  assert.equal(h.publishes.length, 1);
});

Deno.test("stale and duplicate publications without unsettled reads are not checked", async () => {
  let calls = 0;
  const h = await attachedWith({
    checks: [{
      iface: 1,
      ord: 2,
      check: () => {
        calls++;
        return undefined;
      },
    }],
  });
  await subscribed(h, SIGNAL);
  h.socket.deliver(live(SIGNAL, 3n, [3]));
  h.socket.deliver(live(SIGNAL, 3n, [3]));
  const stale = live(SIGNAL, 2n, [2]);
  h.socket.deliver(stale);
  const controller = new AbortController();
  const cancelled = h.session.read(SIGNAL, { signal: controller.signal });
  controller.abort();
  await assert.rejects(cancelled);
  h.socket.deliver(live(SIGNAL, 3n, [3]));
  assert.equal(calls, 1);
  assert.equal(h.publishes.length, 1);
  assertNotes(h.notes, [{ note: "discarded", reason: "stale", frame: stale }]);
});

Deno.test("a duplicate or stale frame answering unsettled reads is checked once", async () => {
  for (const seq of [3n, 2n]) {
    let calls = 0;
    let refuse = false;
    const h = await attachedWith({
      checks: [{
        iface: 1,
        ord: 2,
        check: () => {
          calls++;
          return refuse ? "corrupt" : undefined;
        },
      }],
    });
    await subscribed(h, SIGNAL);
    h.socket.deliver(live(SIGNAL, 3n, [3]));
    const held = h.session.sample(1, 2);
    refuse = true;
    const first = h.session.read(SIGNAL);
    const second = h.session.read(SIGNAL);
    h.socket.deliver(live(SIGNAL, seq, [3]));
    const sample = await first;
    assert.deepEqual(sample, {
      provenance: "invalid",
      envelope: { stamp: 100n + seq, seq },
      payload: null,
      lastGood: Uint8Array.of(3),
      detected: "corrupt",
    });
    assert.strictEqual(await second, sample);
    assert.equal(calls, 2);
    assert.strictEqual(h.session.sample(1, 2), held);
    assert.equal(h.publishes.length, 1);
    assert.deepEqual(h.notes, []);
  }
});

Deno.test("unsubscribe drops lastGood but retains the registered signal check", async () => {
  const h = await attachedWith({
    checks: [{
      iface: 1,
      ord: 2,
      check: (bytes) => bytes[0] === 9 ? "corrupt" : undefined,
    }],
  });
  await subscribed(h, SIGNAL);
  h.socket.deliver(live(SIGNAL, 1n, [1]));
  h.session.unsubscribe(SIGNAL);
  await subscribed(h, SIGNAL);
  h.socket.deliver(live(SIGNAL, 1n, [9]));
  assert.deepEqual(h.session.sample(1, 2), {
    provenance: "invalid",
    envelope: { stamp: 101n, seq: 1n },
    payload: null,
    lastGood: null,
    detected: "corrupt",
  });
});

Deno.test("signal check numbers are validated before sockets and after session end", async () => {
  const h = await attached();
  for (const number of [0, 4294967296, 1.5, NaN]) {
    for (const [iface, ord] of [[number, 2], [1, number]]) {
      const bad = start("veh.cabin", {
        checks: [{ iface, ord, check: () => undefined }],
      });
      await assert.rejects(bad.pending, RangeError);
      assert.equal(bad.sockets.length, 0);
      assert.throws(
        () => h.session.checkWith(iface, ord, () => undefined),
        RangeError,
      );
    }
  }
  h.session.close();
  for (const number of [0, 4294967296, 1.5, NaN]) {
    assert.throws(
      () => h.session.checkWith(number, 2, () => undefined),
      RangeError,
    );
    assert.throws(
      () => h.session.checkWith(1, number, () => undefined),
      RangeError,
    );
  }
  const sent = h.socket.sent.length;
  h.session.checkWith(4294967295, 4294967295, () => {
    assert.fail("ended check ran");
  });
  assert.equal(h.socket.sent.length, sent);
});

Deno.test("later signal check entries replace earlier ones and do not affect other targets", async () => {
  const h = await attachedWith({
    checks: [
      {
        iface: 1,
        ord: 2,
        check: () => {
          assert.fail("replaced check ran");
        },
      },
      { iface: 1, ord: 2, check: () => "corrupt" },
      {
        iface: 1,
        ord: 5,
        check: () => {
          assert.fail("fixed check ran");
        },
      },
    ],
  });
  const other = { kind: Kind.Signal, iface: 2, ord: 2 };
  const neighbor = { kind: Kind.Signal, iface: 1, ord: 3 };
  for (const target of [SIGNAL, other, neighbor]) await subscribed(h, target);
  h.socket.deliver(live(SIGNAL, 1n, [1]));
  h.socket.deliver(live(other, 1n, [2]));
  h.socket.deliver(live(neighbor, 1n, [3]));
  assert.equal(h.session.sample(1, 2)!.detected, "corrupt");
  assert.equal(h.session.sample(2, 2)!.provenance, "live");
  assert.equal(h.session.sample(1, 3)!.provenance, "live");
  const reading = h.session.read(FIXED);
  h.socket.deliver(live(FIXED, 0n, [5]));
  assert.equal((await reading).provenance, "live");
  assert.deepEqual(h.notes, []);
});

/** The invalid sample of an over-limit payload with no held good value. */
function invalidSample(frame: Frame): Sample {
  assert.ok("envelope" in frame);
  return {
    provenance: "invalid",
    envelope: frame.envelope,
    payload: null,
    lastGood: null,
    detected: "corrupt",
  };
}

for (const recheck of [false, true]) {
  for (const end of ["close", "unsubscribe"] as const) {
    Deno.test(`a check-failed listener can ${end} after ${recheck ? "rechecking" : "publishing"} without restoring held state`, async () => {
      const error = new Error("check failed");
      let refuse = false;
      let observed: Sample | undefined;
      let published = 0;
      const notes: Note[] = [];
      const h = await attachedWith({
        checks: [{
          iface: 1,
          ord: 2,
          check: () => {
            if (refuse) throw error;
            return undefined;
          },
        }],
        onNote: (note) => {
          notes.push(note);
          if (note.note !== "check-failed") return;
          observed = h.session.sample(1, 2);
          published = h.publishes.length;
          if (end === "close") h.session.close();
          else h.session.unsubscribe(SIGNAL);
        },
      });
      await subscribed(h, SIGNAL);
      h.socket.deliver(live(SIGNAL, 1n, [1]));
      refuse = true;
      if (recheck) {
        h.session.checkWith(1, 2, () => {
          throw error;
        });
      } else {
        const reading = handled(h.session.read(SIGNAL));
        h.socket.deliver(live(SIGNAL, 2n, [2]));
        assert.equal((await reading).provenance, "invalid");
      }
      assert.equal(observed?.provenance, "invalid");
      assert.equal(published, recheck ? 1 : 2);
      assert.equal(h.session.sample(1, 2), undefined);
      assert.equal(h.publishes.length, recheck ? 1 : 2);
      assert.deepEqual(notes, [{
        note: "check-failed",
        iface: 1,
        ord: 2,
        error,
      }]);
    });
  }
}

/**
 * The generated table of an interface that a nested member names. Its signal
 * `2` is limited to 100 bytes and its event `3` to 50 bytes.
 */
const NESTED_TARGET = {
  iface: 5,
  level: { iface: 5, ord: 2, kind: "signal", limit: 100 },
  moved: { iface: 5, ord: 3, kind: "event", limit: 50 },
} as const;

/**
 * The generated table of an interface with a signal of its own on ordinal 2
 * and two instances of a nested member, numbered 7 and 6.
 */
const NESTING = {
  iface: 1,
  brightness: { iface: 1, ord: 2, kind: "signal", limit: 200 },
  slots: { ord: 4, kind: "nested", instances: [7, 6], table: NESTED_TARGET },
} as const satisfies InterfaceTable;

const SLOT_SIGNAL = (iface: number): Target => ({
  kind: Kind.Signal,
  iface,
  ord: 2,
});

Deno.test("a limit on a member of a nested interface applies under the number of each instance", async () => {
  const h = await attachedWith({ interfaces: [NESTING] });
  for (const iface of [7, 6]) {
    const target = SLOT_SIGNAL(iface);
    await subscribed(h, target);
    h.socket.deliver(liveOf(target, 1n, 100));
    h.socket.deliver(liveOf(target, 2n, 101));
  }
  assert.deepEqual(
    h.publishes.map((p) => [p.target.iface, p.sample.provenance]),
    [[7, "live"], [7, "invalid"], [6, "live"], [6, "invalid"]],
  );
  assert.deepEqual(h.notes, []);
});

Deno.test("a limit on a member of a nested interface does not apply under the number of the nested interface unless its table is given", async () => {
  const h = await attachedWith({ interfaces: [NESTING] });
  const own = SLOT_SIGNAL(5);
  await subscribed(h, own);
  h.socket.deliver(liveOf(own, 1n, 101));
  assert.equal(h.publishes[0].sample.provenance, "live");
});

Deno.test("a table given at the top level and through a nested member records the nested interface under its own number too", async () => {
  const h = await attachedWith({ interfaces: [NESTING, NESTED_TARGET] });
  const own = SLOT_SIGNAL(5);
  await subscribed(h, own);
  h.socket.deliver(liveOf(own, 1n, 101));
  assert.equal(h.publishes[0].sample.provenance, "invalid");
});

Deno.test("the kind of a member of an instance of a nested member is known by number", async () => {
  const h = await attachedWith({ interfaces: [NESTING] });
  const members: [number, number, Kind][] = [[7, 2, Kind.Signal], [
    6,
    3,
    Kind.Event,
  ]];
  for (const [iface, ord, kind] of members) {
    const done = h.session.subscribe(iface, ord);
    h.socket.deliver(accepted({ kind, iface, ord }));
    await done;
  }
  assert.deepEqual(h.notes, []);
});

Deno.test("a nested entry records nothing under its own ordinal or under the number of its outer interface", async () => {
  const h = await attachedWith({ interfaces: [NESTING] });
  await assert.rejects(h.session.subscribe(1, 4), RangeError);
  await assert.rejects(h.session.subscribe(7, 4), RangeError);
  await assert.rejects(h.session.subscribe(7, 1), RangeError);
});

Deno.test("an outer member and a nested member with the same ordinal keep their own kinds and limits", async () => {
  const h = await attachedWith({ interfaces: [NESTING] });
  // Ordinal 2 is the outer signal on 1 (limit 200) and the nested signal on 7
  // (limit 100); ordinal 3 is the nested event on 7 and nothing on 1.
  const outer = SLOT_SIGNAL(1);
  const inner = SLOT_SIGNAL(7);
  await subscribed(h, outer);
  await subscribed(h, inner);
  h.socket.deliver(liveOf(outer, 1n, 200));
  h.socket.deliver(liveOf(inner, 2n, 101));
  assert.deepEqual(
    h.publishes.map((p) => [p.target.iface, p.sample.provenance]),
    [[1, "live"], [7, "invalid"]],
  );
  await assert.rejects(h.session.subscribe(1, 3), RangeError);
});

Deno.test("an event of a nested member is refused above its limit under the number of an instance", async () => {
  const h = await attachedWith({ interfaces: [NESTING] });
  const target: Target = { kind: Kind.Event, iface: 6, ord: 3 };
  await subscribed(h, target);
  h.socket.deliver({
    form: "occurrence",
    target,
    envelope: { stamp: 1n, seq: 1n },
    payload: new Uint8Array(51),
  });
  assert.deepEqual(h.occurrences.map((o) => o.detected), ["corrupt"]);
});
