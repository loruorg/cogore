import type { BoardRenderer } from "./canvas";
import { fastGraphics } from "./graphics-speed";
import type { NodeStateView } from "./node-state";
import { WEBGL_OPTIONS, webglRenderer } from "./webgl";
import {
  type RendererReply,
  type RendererRequest,
  SceneReceiver,
  TrafficReceiver,
} from "./worker-transport";

const scope = globalThis as unknown as {
  onmessage: (event: MessageEvent<RendererRequest>) => void;
  postMessage(message: RendererReply, transfer: Transferable[]): void;
};
let renderer: BoardRenderer<OffscreenCanvas> | undefined;
let failed = false,
  drawing = false,
  first = true;
let states: NodeStateView | undefined;
const scene = new SceneReceiver(),
  traffic = new TrafficReceiver();
const send = (reply: RendererReply) => {
  const buffer = "buffer" in reply ? reply.buffer : undefined;
  scope.postMessage(reply, buffer ? [buffer] : []);
};
const failure = (error: unknown, buffer?: ArrayBuffer) => {
  failed = true;
  send({
    type: "error",
    message: error instanceof Error ? error.message : "The board worker failed.",
    ...(buffer ? { buffer } : {}),
  });
};

async function start(canvas: OffscreenCanvas, measure: boolean) {
  const gl = canvas.getContext("webgl2", WEBGL_OPTIONS);
  if (measure && gl && !(await fastGraphics(gl))) throw new Error("WebGL is too slow here.");
  return webglRenderer(canvas);
}

/** Check completion off the input thread before the first visible swap. */
async function completeFirstImage(canvas: OffscreenCanvas) {
  const gl = canvas.getContext("webgl2");
  if (!gl) throw new Error("The board context is not available.");
  const fence = gl.fenceSync(gl.SYNC_GPU_COMMANDS_COMPLETE, 0);
  if (!fence) throw new Error("The board frame fence is not available.");
  const deadline = performance.now() + 5000;
  try {
    gl.flush();
    for (;;) {
      const status = gl.clientWaitSync(fence, 0, 0);
      if (status === gl.WAIT_FAILED || gl.isContextLost())
        throw new Error("The first board image failed.");
      if (status !== gl.TIMEOUT_EXPIRED) break;
      if (performance.now() >= deadline) throw new Error("The first board image timed out.");
      await new Promise<void>((resolve) => setTimeout(resolve, 4));
    }
    // The placeholder image is committed at the end of the drawing task.
    await new Promise<void>((resolve) => setTimeout(resolve, 0));
  } finally {
    gl.deleteSync(fence);
  }
}

scope.onmessage = (event) => {
  const message = event.data;
  if (message.type === "init") {
    if (renderer || drawing || failed)
      return failure(new Error("The board worker is already initialized."));
    drawing = true;
    message.canvas.addEventListener("webglcontextlost", (event) => {
      event.preventDefault();
      failure(new Error("The board context was lost."));
    });
    void start(message.canvas, message.measure)
      .then((next) => {
        renderer = next;
        drawing = false;
        if (!failed) send({ type: "ready" });
      })
      .catch(failure);
    return;
  }
  const buffer = message.traffic?.buffer;
  if (!renderer || failed || drawing) {
    failure(new Error("The board worker cannot accept this frame."), buffer);
    return;
  }
  const target = renderer;
  drawing = true;
  void (async () => {
    const begin = performance.now();
    if (message.scene) scene.apply(message.scene);
    if (message.traffic) traffic.apply(message.traffic);
    if (message.states) states = message.states;
    target.resize(message.width, message.height, message.dpr);
    target.draw(
      scene.primitives,
      message.camera,
      message.background,
      message.traffic ? traffic.traffic : undefined,
      message.colors,
      message.quality,
      message.sceneTime,
      states,
    );
    const drawMs = performance.now() - begin;
    if (first && !target.pendingResize) {
      await completeFirstImage(target.canvas);
      first = false;
    }
    drawing = false;
    send({
      type: "frame",
      id: message.id,
      pendingResize: !!target.pendingResize,
      streamCount: message.traffic ? traffic.traffic.streams.count : 0,
      drawMs,
      ...(buffer ? { buffer } : {}),
    });
  })().catch((error: unknown) => {
    drawing = false;
    failure(error, buffer);
  });
};
