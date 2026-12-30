import type { Camera } from "../model/board";
import type { BoardRenderer } from "./canvas";
import { type NodeStateView, STATE_FLOATS } from "./node-state";
import type { RenderQuality } from "./quality";
import { RendererUnavailableError } from "./renderer-capacity";
import type { BoardColors, Primitive } from "./scene";
import { sceneGeneration } from "./scene-cache";
import type { Traffic } from "./traffic";
import {
  type RendererReply,
  type RendererRequest,
  type RenderFrame,
  SceneSender,
  TrafficSender,
} from "./worker-transport";

export interface RendererPort {
  postMessage(message: RendererRequest, transfer: Transferable[]): void;
  onmessage: ((event: MessageEvent<RendererReply>) => void) | null;
  onerror: ((event: ErrorEvent) => void) | null;
  onmessageerror: ((event: MessageEvent) => void) | null;
  terminate(): void;
}
interface DrawState {
  primitives: Primitive[];
  camera: Camera;
  background: string;
  traffic: Traffic | undefined;
  colors: BoardColors | undefined;
  quality: RenderQuality | undefined;
  sceneTime: number;
  states: NodeStateView | undefined;
}

/** One frame in flight. New input replaces pending state, never already-sent bytes. */
export class WorkerRenderer implements BoardRenderer {
  readonly ready: Promise<void>;
  private resolveReady!: () => void;
  private rejectReady!: (error: Error) => void;
  private readonly scene = new SceneSender();
  private readonly traffic = new TrafficSender();
  private buffer = new ArrayBuffer(0);
  private state: DrawState | undefined;
  private available = false;
  private stopped = false;
  private error: Error | undefined;
  private timeout: ReturnType<typeof setTimeout>;
  private frameId = 0;
  private inFlight = 0;
  private sentRevision = 0;
  private revision = 0;
  private paintedRevision = 0;
  private width = 1;
  private height = 1;
  private dpr = 1;
  private resizeRevision = 0;
  private sentResize = 0;
  private paintedResize = -1;
  private resizeDeadline = 0;
  private visible = true;
  private hiddenAt = 0;
  private visualRevision = 0;
  private sentVisual = 0;
  private paintedVisual = -1;
  private geometryGeneration = -1;
  private cameraX = NaN;
  private cameraY = NaN;
  private cameraZoom = NaN;
  private trafficSource: Traffic | undefined;
  private trafficReset = -1;
  private trafficTraces = -1;
  private trafficEpoch = -1;
  private trafficLayout = -1;
  private sentSceneTime = 0;
  private stateSource: NodeStateView | undefined;
  private stateRevision = -1;
  private sentStates: NodeStateView | undefined;
  private sentStateRevision = -1;
  sceneTime = -Infinity;
  streamCount = 0;
  /** Worker CPU time of the last presented frame. */
  drawMs = 0;
  private readonly waiters: {
    revision: number;
    resolve: () => void;
    reject: (error: Error) => void;
  }[] = [];
  onFailure: ((error: Error) => void) | undefined;
  onPresented: (() => void) | undefined;

  constructor(
    readonly canvas: HTMLCanvasElement,
    private readonly port: RendererPort,
  ) {
    this.ready = new Promise<void>((resolve, reject) => {
      this.resolveReady = resolve;
      this.rejectReady = reject;
    });
    this.timeout = setTimeout(() => this.fail("The board worker did not start."), 10000);
    port.onmessage = ({ data }) => this.receive(data);
    port.onerror = (event) => {
      event.preventDefault();
      this.fail(event.message || "The board worker failed.");
    };
    port.onmessageerror = () => this.fail("The board worker reply is invalid.");
  }

  get pendingResize() {
    return !this.stopped && this.paintedResize !== this.resizeRevision;
  }
  get pendingFrame() {
    return !this.stopped && (this.paintedRevision !== this.revision || this.pendingResize);
  }
  get currentImage() {
    return !this.stopped && !this.pendingResize && this.visualRevision === this.paintedVisual;
  }
  setVisible(visible: boolean) {
    if (this.stopped || this.visible === visible) return;
    this.visible = visible;
    clearTimeout(this.timeout);
    if (!visible) {
      this.hiddenAt = Date.now();
      return;
    }
    if (this.resizeDeadline) this.resizeDeadline += Date.now() - this.hiddenAt;
    if (!this.available || this.inFlight)
      this.timeout = setTimeout(() => this.fail("The board worker did not respond."), 10000);
    this.send();
  }
  resize(width: number, height: number, dpr: number) {
    if (width !== this.width || height !== this.height || dpr !== this.dpr) {
      this.width = width;
      this.height = height;
      this.dpr = dpr;
      this.resizeRevision++;
      this.visualRevision++;
    }
    this.canvas.style.width = `${width}px`;
    this.canvas.style.height = `${height}px`;
  }
  draw(
    primitives: Primitive[],
    camera: Camera,
    background: string,
    traffic?: Traffic,
    colors?: BoardColors,
    quality?: RenderQuality,
    sceneTime = 1e9,
    states?: NodeStateView,
  ) {
    if (this.error) throw this.error;
    if (this.stopped) return;
    const generation = sceneGeneration(primitives);
    if (states !== this.stateSource || (states?.revision ?? -1) !== this.stateRevision) {
      this.stateSource = states;
      this.stateRevision = states?.revision ?? -1;
      this.visualRevision++;
    }
    if (
      this.state?.primitives !== primitives ||
      this.geometryGeneration !== generation ||
      this.cameraX !== camera.x ||
      this.cameraY !== camera.y ||
      this.cameraZoom !== camera.zoom ||
      this.state?.colors !== colors ||
      this.state?.background !== background ||
      this.trafficSource !== traffic ||
      this.trafficReset !== (traffic?.resetRevision ?? -1) ||
      this.trafficTraces !== (traffic?.traces.revision ?? -1) ||
      this.trafficEpoch !== (traffic?.layout?.epoch ?? -1) ||
      this.trafficLayout !== (traffic?.layout?.revision ?? -1)
    )
      this.visualRevision++;
    this.geometryGeneration = generation;
    this.cameraX = camera.x;
    this.cameraY = camera.y;
    this.cameraZoom = camera.zoom;
    this.trafficSource = traffic;
    this.trafficReset = traffic?.resetRevision ?? -1;
    this.trafficTraces = traffic?.traces.revision ?? -1;
    this.trafficEpoch = traffic?.layout?.epoch ?? -1;
    this.trafficLayout = traffic?.layout?.revision ?? -1;
    this.state = { primitives, camera, background, traffic, colors, quality, sceneTime, states };
    this.revision++;
    this.send();
  }

  /** Resolve after the requested frame and its complete resize have reached the worker. */
  presented(): Promise<void> {
    if (this.error) return Promise.reject(this.error);
    if (this.stopped) return Promise.reject(new Error("The board renderer is closed."));
    if (this.paintedRevision >= this.revision && !this.pendingResize) return Promise.resolve();
    return new Promise<void>((resolve, reject) =>
      this.waiters.push({ revision: this.revision, resolve, reject }),
    );
  }

  private send() {
    const state = this.state;
    if (
      !state ||
      !this.available ||
      !this.visible ||
      this.stopped ||
      this.inFlight ||
      this.sentRevision === this.revision
    )
      return;
    const scene = this.scene.encode(state.primitives);
    const traffic = state.traffic ? this.traffic.encode(state.traffic, this.buffer) : undefined;
    const quality = state.quality;
    let states: NodeStateView | undefined;
    if (
      state.states &&
      (state.states !== this.sentStates || state.states.revision !== this.sentStateRevision)
    ) {
      // Copy only used slots. Structured clone keeps the retained array on this thread.
      states = {
        data: state.states.data.slice(0, Math.max(1, state.states.slots) * STATE_FLOATS),
        slots: state.states.slots,
        revision: state.states.revision,
      };
      this.sentStates = state.states;
      this.sentStateRevision = state.states.revision;
    }
    const message: RenderFrame = {
      type: "frame",
      id: ++this.frameId,
      width: this.width,
      height: this.height,
      dpr: this.dpr,
      camera: { x: state.camera.x, y: state.camera.y, zoom: state.camera.zoom },
      background: state.background,
      sceneTime: state.sceneTime,
      ...(scene ? { scene } : {}),
      ...(traffic ? { traffic } : {}),
      ...(state.colors ? { colors: state.colors } : {}),
      ...(states ? { states } : {}),
      ...(quality
        ? {
            quality: {
              density: quality.density,
              dpr: quality.dpr,
              shimmer: quality.shimmer,
              streamThreshold: quality.streamThreshold,
            },
          }
        : {}),
    };
    this.inFlight = message.id;
    this.sentRevision = this.revision;
    this.sentResize = this.resizeRevision;
    this.sentVisual = this.visualRevision;
    this.sentSceneTime = state.sceneTime;
    if (this.pendingResize && !this.resizeDeadline) this.resizeDeadline = Date.now() + 10000;
    clearTimeout(this.timeout);
    this.timeout = setTimeout(() => this.fail("The board worker did not return its frame."), 10000);
    try {
      this.port.postMessage(message, traffic ? [traffic.buffer] : []);
    } catch (error) {
      this.fail(error instanceof Error ? error.message : "The board frame could not be sent.");
    }
  }

  private receive(reply: RendererReply) {
    if (this.stopped) return;
    if (reply.type === "error") {
      this.fail(reply.message);
      return;
    }
    if (reply.type === "ready") {
      if (this.available) return this.fail("The board worker started twice.");
      clearTimeout(this.timeout);
      this.available = true;
      this.resolveReady();
      this.send();
      return;
    }
    if (reply.id !== this.inFlight || !this.inFlight)
      return this.fail("The board frame reply is out of order.");
    clearTimeout(this.timeout);
    if (reply.buffer) this.buffer = reply.buffer;
    this.inFlight = 0;
    if (!reply.pendingResize) {
      this.streamCount = reply.streamCount;
      this.drawMs = reply.drawMs ?? 0;
      this.sceneTime = this.sentSceneTime;
      this.paintedRevision = this.sentRevision;
      this.paintedResize = this.sentResize;
      this.paintedVisual = this.sentVisual;
      if (!this.pendingResize) this.resizeDeadline = 0;
      for (let i = this.waiters.length - 1; i >= 0; i--) {
        const waiter = this.waiters[i];
        if (waiter && waiter.revision <= this.paintedRevision && !this.pendingResize) {
          waiter.resolve();
          this.waiters.splice(i, 1);
        }
      }
      this.onPresented?.();
    } else if (this.revision === this.sentRevision) {
      // A fence retry is needed even when the board is idle.
      this.revision++;
    }
    if (
      this.visible &&
      this.pendingResize &&
      this.resizeDeadline &&
      Date.now() >= this.resizeDeadline
    )
      return this.fail("The board resize did not complete.");
    // Yield retries so pending GPU work can finish. At most one task is queued.
    if (reply.pendingResize && this.visible) this.timeout = setTimeout(() => this.send(), 16);
    else this.send();
  }

  private fail(message: string) {
    if (this.stopped) return;
    this.error = new RendererUnavailableError(message);
    this.rejectReady(this.error);
    const callback = this.onFailure;
    this.close(this.error);
    callback?.(this.error);
  }
  private close(error: Error) {
    this.stopped = true;
    clearTimeout(this.timeout);
    this.port.onmessage = this.port.onerror = this.port.onmessageerror = null;
    this.port.terminate();
    for (const waiter of this.waiters) waiter.reject(error);
    this.waiters.length = 0;
    this.state = undefined;
    this.buffer = new ArrayBuffer(0);
  }
  destroy() {
    if (!this.stopped) {
      const error = new Error("The board renderer is closed.");
      this.rejectReady(error);
      this.close(error);
    }
    this.canvas.remove();
  }
}

/** With `measure`, a browser that draws WebGL on the processor fails the start. */
export function startWorkerRenderer(measure: boolean): WorkerRenderer {
  const canvas = document.createElement("canvas");
  const surface = canvas.transferControlToOffscreen();
  const port = new Worker(new URL("./render-worker.ts", import.meta.url), { type: "module" });
  const renderer = new WorkerRenderer(canvas, port);
  try {
    port.postMessage({ type: "init", canvas: surface, measure } satisfies RendererRequest, [
      surface,
    ]);
    return renderer;
  } catch (error) {
    void renderer.ready.catch(() => {});
    renderer.destroy();
    throw error;
  }
}
