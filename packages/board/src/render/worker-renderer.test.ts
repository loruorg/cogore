import { afterEach, expect, it, vi } from "vitest";
import type { Primitive } from "./scene";
import { Traffic } from "./traffic";
import { type RendererPort, WorkerRenderer } from "./worker-renderer";
import type { RendererReply, RendererRequest, RenderFrame } from "./worker-transport";

afterEach(() => vi.useRealTimers());
function fixture() {
  const messages: RendererRequest[] = [];
  const port: RendererPort = {
    onmessage: null,
    onerror: null,
    onmessageerror: null,
    postMessage: (message, transfer) => messages.push(structuredClone(message, { transfer })),
    terminate: vi.fn(),
  };
  const canvas = { style: { width: "", height: "" }, remove: vi.fn() };
  const renderer = new WorkerRenderer(canvas as unknown as HTMLCanvasElement, port);
  const reply = (data: RendererReply) => port.onmessage?.({ data } as MessageEvent<RendererReply>);
  const ready = () => reply({ type: "ready" });
  const ack = (pendingResize = false) => {
    const frame = messages.at(-1) as RenderFrame;
    const buffer = frame.traffic?.buffer;
    const message: RendererReply = {
      type: "frame",
      id: frame.id,
      pendingResize,
      streamCount: 0,
      ...(buffer ? { buffer } : {}),
    };
    reply(structuredClone(message, { transfer: buffer ? [buffer] : [] }));
  };
  const primitives: Primitive[] = [
    { kind: "text", text: "Service", color: "#ffffff", point: { x: 1, y: 2 }, size: 14 },
  ];
  const draw = (x = 0, traffic?: Traffic) =>
    renderer.draw(primitives, { x, y: 0, zoom: 1 }, "#101010", traffic);
  return { renderer, canvas, port, messages, reply, ready, ack, draw, primitives };
}

it("keeps one transferred frame in flight and sends only the latest pending camera", async () => {
  const { renderer, ready, draw, messages, ack } = fixture();
  draw(1);
  draw(2);
  expect(messages).toHaveLength(0);
  ready();
  await renderer.ready;
  expect(messages).toHaveLength(1);
  expect(messages[0]).toMatchObject({ camera: { x: 2 } });
  draw(3);
  draw(4);
  const painted = vi.fn();
  const done = renderer.presented().then(painted);
  expect(messages).toHaveLength(1);
  ack();
  expect(messages).toHaveLength(2);
  expect(messages[1]).toMatchObject({ camera: { x: 4 } });
  expect(messages[1]).not.toHaveProperty("scene");
  await Promise.resolve();
  expect(painted).not.toHaveBeenCalled();
  ack();
  await done;
  expect(painted).toHaveBeenCalledOnce();
  renderer.destroy();
});

it("encodes traffic only at send time and returns the same buffer for the next frame", async () => {
  const { renderer, ready, draw, messages, ack } = fixture();
  ready();
  await renderer.ready;
  const traffic = new Traffic();
  draw(1, traffic);
  const first = messages[0] as RenderFrame;
  const capacity = first.traffic?.buffer.byteLength;
  traffic.now = 27;
  draw(2, traffic);
  traffic.now = 53;
  draw(3, traffic);
  expect(messages).toHaveLength(1);
  ack();
  expect(first.traffic?.buffer.byteLength).toBe(0);
  const next = messages[1] as RenderFrame;
  expect(next.traffic?.state.now).toBe(53);
  expect(next.traffic?.floats).toBe(0);
  expect(next.traffic?.buffer.byteLength).toBe(capacity);
  ack();
  await renderer.presented();
  renderer.destroy();
});

it("does not accept an old resize as the latest complete image and retries a busy fence", async () => {
  vi.useFakeTimers();
  const { renderer, ready, draw, ack, messages } = fixture();
  ready();
  await renderer.ready;
  renderer.resize(400, 300, 2);
  draw();
  renderer.resize(500, 350, 1);
  draw();
  const done = renderer.presented();
  ack();
  expect(renderer.pendingResize).toBe(true);
  expect(messages[1]).toMatchObject({ width: 500, height: 350, dpr: 1 });
  ack(true);
  expect(messages).toHaveLength(2);
  await vi.advanceTimersByTimeAsync(16);
  expect(messages).toHaveLength(3);
  ack();
  await done;
  expect(renderer.pendingResize).toBe(false);
  renderer.destroy();
});

it("closes a failed or lost worker once and rejects pending presentation", async () => {
  vi.useFakeTimers();
  const { renderer, ready, draw, port } = fixture();
  ready();
  await renderer.ready;
  draw();
  const failed = vi.fn();
  renderer.onFailure = failed;
  const done = renderer.presented();
  const check = expect(done).rejects.toThrow("did not return");
  await vi.advanceTimersByTimeAsync(10000);
  await check;
  expect(failed).toHaveBeenCalledOnce();
  expect(port.terminate).toHaveBeenCalledOnce();
  expect(() => draw()).toThrow("did not return");
  renderer.destroy();
  expect(port.terminate).toHaveBeenCalledOnce();
});

it("does not renew the resize deadline when the worker keeps reporting a busy fence", async () => {
  vi.useFakeTimers();
  const { renderer, ready, draw, ack, port } = fixture();
  ready();
  await renderer.ready;
  renderer.resize(500, 300, 2);
  draw();
  const failed = vi.fn();
  renderer.onFailure = failed;
  const done = expect(renderer.presented()).rejects.toThrow("resize did not complete");
  for (let time = 0; time <= 10016 && port.onmessage; time += 16) {
    ack(true);
    await vi.advanceTimersByTimeAsync(16);
  }
  await done;
  expect(failed).toHaveBeenCalledOnce();
  expect(port.terminate).toHaveBeenCalledOnce();
  renderer.destroy();
});

it("rejects stale acknowledgments and drops replies after destruction", async () => {
  const { renderer, ready, draw, port, reply, canvas } = fixture();
  ready();
  await renderer.ready;
  draw();
  const done = renderer.presented();
  const check = expect(done).rejects.toThrow("out of order");
  reply({ type: "frame", id: 92, pendingResize: false, streamCount: 0 });
  await check;
  expect(port.terminate).toHaveBeenCalledOnce();
  reply({ type: "ready" });
  renderer.destroy();
  expect(canvas.remove).toHaveBeenCalledOnce();
  expect(port.onmessage).toBeNull();
});

it("cleans up initialization timeout and destruction before readiness", async () => {
  vi.useFakeTimers();
  const first = fixture();
  const failed = expect(first.renderer.ready).rejects.toThrow("did not start");
  await vi.advanceTimersByTimeAsync(10000);
  await failed;
  expect(first.port.terminate).toHaveBeenCalledOnce();
  const second = fixture();
  const closed = expect(second.renderer.ready).rejects.toThrow("closed");
  second.renderer.destroy();
  await closed;
  expect(second.port.terminate).toHaveBeenCalledOnce();
});

it("keeps the first image pending until edits, camera, theme and traffic reset are current", async () => {
  const { renderer, ready, ack, primitives } = fixture();
  const camera = { x: 0, y: 0, zoom: 1 };
  const traffic = new Traffic();
  let scene = primitives;
  let mask = "#101010";
  const draw = () => renderer.draw(scene, camera, mask, traffic);
  ready();
  await renderer.ready;
  draw();
  expect(renderer.currentImage).toBe(false);
  ack();
  expect(renderer.currentImage).toBe(true);
  for (const change of [
    () => {
      camera.x = 20;
    },
    () => {
      scene = [...primitives, ...primitives];
    },
    () => {
      mask = "#f0f0f0";
    },
    () => {
      traffic.clear();
    },
    () => {
      traffic.traces.build([
        [
          { x: 1, y: 2 },
          { x: 3, y: 4 },
        ],
      ]);
    },
    () => {
      traffic.layout = { epoch: 1, revision: 1, connectionIds: ["new-link"] };
    },
    () => {
      traffic.layout = { epoch: 1, revision: 2, connectionIds: ["changed-link"] };
    },
  ]) {
    draw();
    change();
    draw();
    expect(renderer.currentImage).toBe(false);
    ack();
    expect(renderer.currentImage).toBe(false);
    ack();
    expect(renderer.currentImage).toBe(true);
  }
  renderer.destroy();
});

it("can draw or close inside a presentation callback without extra frames", async () => {
  const { renderer, ready, draw, ack, messages, port } = fixture();
  ready();
  await renderer.ready;
  draw();
  let calls = 0;
  renderer.onPresented = () => {
    calls++;
    if (calls === 1) draw(30);
    else renderer.destroy();
  };
  ack();
  expect(messages).toHaveLength(2);
  expect(renderer.currentImage).toBe(false);
  ack();
  expect(calls).toBe(2);
  expect(messages).toHaveLength(2);
  expect(port.terminate).toHaveBeenCalledOnce();
});

it("stops hidden frame submission and sends only the latest state after return", async () => {
  vi.useFakeTimers();
  const { renderer, ready, draw, ack, messages, port } = fixture();
  ready();
  await renderer.ready;
  draw();
  renderer.setVisible(false);
  draw(10);
  ack();
  draw(20);
  await vi.advanceTimersByTimeAsync(60000);
  expect(port.terminate).not.toHaveBeenCalled();
  expect(messages).toHaveLength(1);
  renderer.setVisible(true);
  expect(messages).toHaveLength(2);
  expect(messages[1]).toMatchObject({ camera: { x: 20 } });
  ack();
  await renderer.presented();
  await vi.advanceTimersByTimeAsync(10000);
  expect(messages).toHaveLength(2);
  expect(port.terminate).not.toHaveBeenCalled();
  renderer.destroy();
});

it("suspends initialization and resize deadlines while hidden", async () => {
  vi.useFakeTimers();
  const { renderer, ready, draw, ack, port, messages } = fixture();
  renderer.setVisible(false);
  draw();
  await vi.advanceTimersByTimeAsync(60000);
  ready();
  await renderer.ready;
  expect(messages).toHaveLength(0);
  renderer.setVisible(true);
  await vi.advanceTimersByTimeAsync(5000);
  renderer.setVisible(false);
  ack(true);
  await vi.advanceTimersByTimeAsync(60000);
  expect(port.terminate).not.toHaveBeenCalled();
  renderer.setVisible(true);
  ack();
  await renderer.presented();
  expect(renderer.currentImage).toBe(true);
  renderer.destroy();
});

it("keeps pause pending until both the old and final queued frame are presented", async () => {
  const { renderer, ready, draw, ack } = fixture();
  ready();
  await renderer.ready;
  draw(1);
  draw(2);
  expect(renderer.pendingFrame).toBe(true);
  ack();
  expect(renderer.pendingFrame).toBe(true);
  ack();
  expect(renderer.pendingFrame).toBe(false);
  renderer.resize(600, 400, 1);
  expect(renderer.pendingFrame).toBe(true);
  draw(2);
  ack();
  expect(renderer.pendingFrame).toBe(false);
  renderer.destroy();
});
