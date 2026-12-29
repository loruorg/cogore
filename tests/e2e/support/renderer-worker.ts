import type { Page } from "@playwright/test";

type RendererStats = {
  draws: number;
  trafficDraws: number;
  rateLabels: number;
  atlasResets: number;
  fullScene: number;
  partialScene: number;
  uploads: number;
  textures: number;
  paintedNames: string[];
};
type ProbeChannel = {
  report(stats: RendererStats): void;
  command(callback: (name: string) => void): void;
};
declare global {
  interface Window {
    rendererProof: {
      worker?: Worker;
      created: number;
      terminated: number;
      requested: number;
      /** Frame replies that presented an image. */
      completed: number;
      /** Every frame reply. A reply that waits for a resize presents no image. */
      answered: number;
      mainContexts: number;
      stats: RendererStats;
      command(name: string): Promise<void>;
    };
  }
}

/** This function runs inside the real renderer worker and the fallback page. */
function gpuProbe(channel: ProbeChannel) {
  const stats: RendererStats = {
    draws: 0,
    trafficDraws: 0,
    rateLabels: 0,
    atlasResets: 0,
    fullScene: 0,
    partialScene: 0,
    uploads: 0,
    textures: 0,
    paintedNames: [] as string[],
  };
  let context: WebGL2RenderingContext | undefined;
  let queued = false;
  const report = () => {
    if (queued) return;
    queued = true;
    queueMicrotask(() => {
      queued = false;
      channel.report({ ...stats });
    });
  };
  const gl = WebGL2RenderingContext.prototype;
  const draw = gl.drawArraysInstanced;
  gl.drawArraysInstanced = function (...args) {
    context = this;
    stats.draws++;
    const program = this.getParameter(this.CURRENT_PROGRAM) as WebGLProgram | null;
    if (
      program &&
      args[3] > 0 &&
      (this.getUniformLocation(program, "clock") || this.getUniformLocation(program, "flowClock"))
    )
      stats.trafficDraws++;
    const value = draw.apply(this, args);
    report();
    return value;
  };
  const texture = gl.texImage2D;
  gl.texImage2D = function (this: WebGL2RenderingContext, ...args: unknown[]) {
    if (args[2] === this.RGBA32F) {
      stats.textures++;
      if (this.getParameter(this.ACTIVE_TEXTURE) === this.TEXTURE1) stats.fullScene++;
    }
    report();
    return Reflect.apply(texture, this, args);
  } as typeof texture;
  const update = gl.texSubImage2D;
  gl.texSubImage2D = function (this: WebGL2RenderingContext, ...args: unknown[]) {
    if (args[7] === this.FLOAT) {
      stats.textures++;
      if (this.getParameter(this.ACTIVE_TEXTURE) === this.TEXTURE1) stats.partialScene++;
    }
    report();
    return Reflect.apply(update, this, args);
  } as typeof update;
  for (const name of ["bufferData", "bufferSubData"] as const) {
    const original = gl[name];
    const replacement = function (this: WebGL2RenderingContext, ...args: unknown[]) {
      if (args[0] === this.ARRAY_BUFFER || args[0] === this.ELEMENT_ARRAY_BUFFER) stats.uploads++;
      report();
      return Reflect.apply(original, this, args);
    };
    Object.defineProperty(gl, name, { configurable: true, writable: true, value: replacement });
  }
  const textPrototypes = [];
  if (typeof CanvasRenderingContext2D !== "undefined")
    textPrototypes.push(CanvasRenderingContext2D.prototype);
  if (typeof OffscreenCanvasRenderingContext2D !== "undefined")
    textPrototypes.push(OffscreenCanvasRenderingContext2D.prototype);
  for (const prototype of textPrototypes) {
    const text = prototype.fillText,
      clear = prototype.clearRect;
    prototype.fillText = function (...args) {
      // Link labels read "SQL · 2,000/s".
      if (/ · [0-9.,]+\/s$/u.test(args[0])) stats.rateLabels++;
      if (/^Cache \d+ x/u.test(args[0]) && !stats.paintedNames.includes(args[0]))
        stats.paintedNames.push(args[0]);
      report();
      return text.apply(this, args);
    };
    prototype.clearRect = function (...args) {
      if (this.canvas.width === 2048 && this.canvas.height === 2048) stats.atlasResets++;
      report();
      return clear.apply(this, args);
    };
  }
  channel.command((name) => {
    if (name === "reset") {
      for (const key of Object.keys(stats) as (keyof RendererStats)[]) {
        const value = stats[key];
        if (typeof value === "number") Reflect.set(stats, key, 0);
        else value.length = 0;
      }
      channel.report({ ...stats });
    } else if (name === "lose-context") {
      const extension = context?.getExtension("WEBGL_lose_context");
      if (!extension) throw new Error("The context loss test is not available.");
      extension.loseContext();
    }
  });
}

/** Install test code in the shipped worker chunk. No production test hook is needed. */
export async function observeRenderer(page: Page, beforeLoad?: () => Promise<void>) {
  const source = gpuProbe.toString();
  const init = (install: (channel: ProbeChannel) => void) => {
    const stats = {
      draws: 0,
      trafficDraws: 0,
      rateLabels: 0,
      atlasResets: 0,
      fullScene: 0,
      partialScene: 0,
      uploads: 0,
      textures: 0,
      paintedNames: [] as string[],
    };
    let localCommand: ((name: string) => void) | undefined;
    let commandId = 0;
    const commands = new Map<number, () => void>();
    const state: Window["rendererProof"] = {
      created: 0,
      terminated: 0,
      requested: 0,
      completed: 0,
      answered: 0,
      mainContexts: 0,
      stats,
      command(name) {
        const worker = state.worker;
        if (!worker) {
          localCommand?.(name);
          return Promise.resolve();
        }
        return new Promise<void>((resolve) => {
          const id = ++commandId;
          commands.set(id, resolve);
          worker.postMessage({ rendererProof: name, commandId: id });
        });
      },
    };
    window.rendererProof = state;
    const NativeWorker = Worker;
    window.Worker = class extends NativeWorker {
      private observed: boolean;
      constructor(url: string | URL, options?: WorkerOptions) {
        super(url, options);
        this.observed = String(url).includes("render-worker-");
        if (!this.observed) return;
        state.created++;
        state.worker = this;
        this.addEventListener("message", (event) => {
          if (event.data?.rendererProof) {
            event.stopImmediatePropagation();
            if (event.data.commandId) {
              commands.get(event.data.commandId)?.();
              commands.delete(event.data.commandId);
            } else state.stats = event.data.stats;
          } else if (event.data?.type === "frame") {
            state.answered++;
            if (!event.data.pendingResize) state.completed++;
          }
        });
      }
      postMessage(message: unknown, transfer: Transferable[] | StructuredSerializeOptions = []) {
        if (this.observed && (message as { type?: string }).type === "frame") state.requested++;
        if (Array.isArray(transfer)) super.postMessage(message, transfer);
        else super.postMessage(message, transfer);
      }
      terminate() {
        if (this.observed) {
          state.terminated++;
          delete state.worker;
        }
        super.terminate();
      }
    };
    const get = HTMLCanvasElement.prototype.getContext;
    HTMLCanvasElement.prototype.getContext = function (
      this: HTMLCanvasElement,
      ...args: unknown[]
    ) {
      state.mainContexts++;
      return Reflect.apply(get, this, args);
    } as typeof get;
    install({
      report: (next) => {
        if (!state.worker) state.stats = next;
      },
      command: (callback) => {
        localCommand = callback;
      },
    });
  };
  await page.addInitScript({ content: `(${init.toString()})(${source});` });
  await page.route("**/render-worker-*.js", async (route) => {
    await beforeLoad?.();
    const response = await route.fetch();
    const prefix = `(${source})({
      report(stats) { postMessage({ rendererProof: true, stats }); },
      command(callback) { addEventListener('message', event => {
        if (!event.data?.rendererProof) return;
        event.stopImmediatePropagation(); callback(event.data.rendererProof);
        postMessage({ rendererProof: true, commandId: event.data.commandId });
      }); }
    });\n`;
    await route.fulfill({ response, body: prefix + (await response.text()) });
  });
}

export async function rendererCommand(page: Page, name: string) {
  await page.evaluate((name) => window.rendererProof.command(name), name);
}
