import { afterEach, beforeEach, expect, it, vi } from "vitest";
import fixture from "../../schema/generated/visual-packet.fixture.json";
import type { SimWorkerWireMessage } from "./api";
import { createSimulator } from "./client";

const state = vi.hoisted(() => ({
  receive: undefined as ((event: { data: SimWorkerWireMessage }) => void) | undefined,
  returned: vi.fn(),
  pause: vi.fn(async () => {}),
}));
vi.mock("comlink", () => {
  const releaseProxy = Symbol("release");
  return { releaseProxy, wrap: () => ({ [releaseProxy]: vi.fn(), pause: state.pause }) };
});

beforeEach(() => {
  vi.useFakeTimers();
  vi.clearAllMocks();
  vi.stubGlobal("document", {
    hidden: false,
    addEventListener: vi.fn(),
    removeEventListener: vi.fn(),
  });
  vi.stubGlobal(
    "Worker",
    class {
      postMessage(message: { type: string; buffer?: ArrayBuffer }) {
        if (message.type === "returnFrame") {
          state.returned();
          if (!message.buffer) throw new Error("Missing returned buffer");
          structuredClone(message.buffer, { transfer: [message.buffer] });
        }
      }
      addEventListener(_type: string, receive: typeof state.receive) {
        state.receive = receive;
      }
      terminate() {}
    },
  );
});
afterEach(() => {
  vi.useRealTimers();
  vi.unstubAllGlobals();
});

function frame(tick: number, paused = false) {
  const buffer = Uint8Array.from(fixture.bytes).buffer;
  const bytes = new DataView(buffer);
  bytes.setUint32(24, tick, true);
  bytes.setUint32(28, tick, true);
  bytes.setUint32(16, tick + 1, true);
  state.receive?.({ data: { type: "frame", buffer, paused } });
}

it("returns an undelivered old packet without sending old display callbacks", () => {
  const client = createSimulator();
  const gauge = vi.fn();
  const reader = vi.fn();
  client.onMessage(gauge);
  client.onFrame(reader);
  // A valid loan can also arrive before this client has an active layout.
  frame(0, true);
  state.receive?.({
    data: { ...fixture.layout, epoch: fixture.layout.epoch + 1 } as SimWorkerWireMessage,
  });
  frame(1, true);
  expect(state.returned).toHaveBeenCalledTimes(2);
  expect(gauge).not.toHaveBeenCalled();
  expect(reader).not.toHaveBeenCalled();
  client.dispose();
});

it("keeps v1 and v2 loans until an async reader returns after a layout change", async () => {
  for (const version of [1, 2] as const) {
    const client = createSimulator();
    let finish: () => void = () => {};
    const pending = new Promise<void>((resolve) => {
      finish = resolve;
    });
    const seen: number[] = [];
    client.onFrame(async (view) => {
      seen.push(view.version);
      await pending;
    });
    const message = vi.fn();
    client.onMessage(message);
    state.receive?.({ data: fixture.layout as SimWorkerWireMessage });
    const buffer = Uint8Array.from(fixture.bytes).buffer;
    new DataView(buffer).setUint16(4, version, true);
    const returned = state.returned.mock.calls.length;
    state.receive?.({ data: { type: "frame", buffer, paused: true } });
    state.receive?.({
      data: { ...fixture.layout, epoch: fixture.layout.epoch + 1 } as SimWorkerWireMessage,
    });
    expect(seen).toEqual([version]);
    expect(state.returned.mock.calls.length).toBe(returned);
    expect(buffer.byteLength).toBeGreaterThan(0);
    finish();
    await vi.waitFor(() => expect(state.returned.mock.calls.length).toBe(returned + 1));
    expect(buffer.byteLength).toBe(0);
    expect(message).not.toHaveBeenCalled();
    client.dispose();
  }
});

it("publishes the final gauge before pause, even inside the 4 Hz text interval", () => {
  const client = createSimulator();
  const events: string[] = [];
  let shownTick = -1;
  client.onMessage((message) => {
    if (message.type === "frame") {
      shownTick = message.tick;
      events.push(`frame:${message.tick}`);
    } else if (message.type === "paused") {
      expect(shownTick).toBe(message.tick - 1);
      events.push(`paused:${message.tick}`);
    }
  });
  state.receive?.({ data: fixture.layout as SimWorkerWireMessage });
  frame(0);
  vi.advanceTimersByTime(20);
  frame(7, true);
  expect(events).toEqual(["frame:0", "frame:7", "paused:8"]);
  expect(state.returned).toHaveBeenCalledTimes(2);
  client.dispose();
});

it("holds the final gauge and pause together while a borrowed reader is active", async () => {
  const client = createSimulator();
  const events: string[] = [];
  let finish: () => void = () => {};
  const pending = new Promise<void>((resolve) => {
    finish = resolve;
  });
  client.onFrame(async () => pending);
  client.onMessage((message) => events.push(message.type));
  state.receive?.({ data: fixture.layout as SimWorkerWireMessage });
  frame(1, true);
  expect(events).toEqual([]);
  expect(state.returned).not.toHaveBeenCalled();
  finish();
  await vi.waitFor(() => expect(events).toEqual(["frame", "paused"]));
  expect(state.returned).toHaveBeenCalledTimes(1);
  client.dispose();
});

it("returns an old borrowed buffer without publishing its pause after a new layout", async () => {
  const client = createSimulator();
  const events: string[] = [];
  let finish: () => void = () => {};
  const pending = new Promise<void>((resolve) => {
    finish = resolve;
  });
  client.onFrame(async () => pending);
  client.onMessage((message) => events.push(message.type));
  state.receive?.({ data: fixture.layout as SimWorkerWireMessage });
  frame(1, true);
  state.receive?.({
    data: { ...fixture.layout, epoch: fixture.layout.epoch + 1 } as SimWorkerWireMessage,
  });
  finish();
  await vi.waitFor(() => expect(state.returned).toHaveBeenCalledTimes(1));
  expect(events).toEqual([]);
  client.dispose();
});

it("does not replace a newer gauge with an older async frame", async () => {
  const client = createSimulator();
  const events: string[] = [];
  let finish: () => void = () => {};
  const pending = new Promise<void>((resolve) => {
    finish = resolve;
  });
  client.onFrame((view) => {
    if (view.tick === 1) return pending;
  });
  client.onMessage((message) =>
    events.push(message.type === "frame" ? `frame:${message.tick}` : message.type),
  );
  state.receive?.({ data: fixture.layout as SimWorkerWireMessage });
  frame(1, true);
  frame(7, true);
  expect(events).toEqual(["frame:7", "paused"]);
  finish();
  await vi.waitFor(() => expect(state.returned).toHaveBeenCalledTimes(2));
  expect(events).toEqual(["frame:7", "paused"]);
  client.dispose();
});

it("rejects a pending pause on dispose and rejects later pause calls", async () => {
  state.pause.mockImplementationOnce(() => new Promise<void>(() => {}));
  const client = createSimulator();
  const paused = client.api.pause();
  const rejected = expect(paused).rejects.toThrow("disposed");
  client.dispose();
  await rejected;
  await expect(client.api.pause()).rejects.toThrow("disposed");
});
