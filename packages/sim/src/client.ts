import { type Remote, releaseProxy, wrap } from "comlink";
import type { SimWorker, SimWorkerMessage, SimWorkerWireMessage } from "./api";
import { legacyGaugeFrame, TextFrameCadence } from "./frame-adapter";
import { type FrameLayout, type FrameView, readFrame } from "./packet";

export * from "./api";
export interface SimulatorClient {
  api: Remote<SimWorker>;
  /** Text and controls only. Frame updates are at most 4 Hz. */
  onMessage(listener: (message: SimWorkerMessage) => void): () => void;
  /** Views are valid only during this synchronous call. Copy marks into the GPU ring here. */
  onFrame(listener: (view: FrameView, layout: FrameLayout) => void): () => void;
  onLayout(listener: (layout: FrameLayout) => void): () => void;
  dispose(): void;
}

/** Deliver all borrowed views before the transfer can detach their buffer. */
export function dispatchFrame(
  view: FrameView,
  layout: FrameLayout,
  readers: Iterable<(view: FrameView, layout: FrameLayout) => void>,
  finish: () => void,
): void | Promise<void> {
  let pending: Promise<unknown>[] | undefined;
  let failure: unknown;
  for (const reader of readers) {
    try {
      const result: unknown = reader(view, layout);
      // TypeScript permits an async function where a void callback is expected.
      // Retain the buffer in that case too; never detach a pending reader's view.
      if (result instanceof Promise) {
        pending ??= [];
        pending.push(result);
      }
    } catch (error) {
      failure ??= error;
    }
  }
  if (pending)
    return Promise.allSettled(pending).then((results) => {
      try {
        for (const result of results) if (result.status === "rejected") failure ??= result.reason;
      } finally {
        finish();
      }
      if (failure) throw failure;
    });
  finish();
  if (failure) throw failure;
}

/** The worker owns simulation state. Returned buffers belong to that run epoch. */
export function createSimulator(): SimulatorClient {
  const worker = new Worker(new URL("./worker.ts", import.meta.url), {
    type: "module",
    name: "cogore-sim",
  });
  const remote = wrap<SimWorker>(worker);
  let disposed = false;
  const pendingPauses = new Set<(error: Error) => void>();
  const pause = () => {
    if (disposed) return Promise.reject(new Error("The simulator is disposed."));
    return new Promise<void>((resolve, reject) => {
      pendingPauses.add(reject);
      Promise.resolve(remote.pause()).then(
        () => {
          pendingPauses.delete(reject);
          resolve();
        },
        (error: unknown) => {
          pendingPauses.delete(reject);
          reject(error);
        },
      );
    });
  };
  const api = new Proxy(remote, {
    get(target, property) {
      return property === "pause" ? pause : Reflect.get(target, property);
    },
  });
  const visibility = () => worker.postMessage({ type: "visibility", hidden: document.hidden });
  document.addEventListener("visibilitychange", visibility);
  visibility();
  const listeners = new Set<(message: SimWorkerMessage) => void>();
  const frameListeners = new Set<(view: FrameView, layout: FrameLayout) => void>();
  const layoutListeners = new Set<(layout: FrameLayout) => void>();
  let layout: FrameLayout | undefined;
  let deliveredSequence = -1;
  const textCadence = new TextFrameCadence();
  worker.addEventListener("message", (event: MessageEvent<SimWorkerWireMessage>) => {
    const message = event.data;
    if (message?.type === "layout") {
      layout = message;
      deliveredSequence = -1;
      textCadence.reset();
      for (const listener of layoutListeners) listener(message);
      return;
    }
    if (message?.type === "frame") {
      const returnUnused = () => {
        try {
          // An old valid packet still owns a pool loan. Return that storage
          // without showing its data against the current board layout.
          const unused = readFrame(message.buffer);
          if (layout && unused.epoch === layout.epoch) return;
          worker.postMessage(
            { type: "returnFrame", epoch: unused.epoch, buffer: message.buffer },
            { transfer: [message.buffer] },
          );
        } catch {
          // A malformed packet cannot supply a trusted return identity.
        }
      };
      if (!layout) {
        returnUnused();
        return;
      }
      const frameLayout = layout;
      let view: FrameView;
      try {
        view = readFrame(message.buffer, frameLayout);
      } catch {
        returnUnused();
        return;
      }
      const delivered = dispatchFrame(view, frameLayout, frameListeners, () => {
        try {
          // An async reader can finish after a new run or a newer frame. Its
          // buffer still returns, but its old gauges must not replace new data.
          if (layout !== frameLayout || view.sequence <= deliveredSequence) return;
          deliveredSequence = view.sequence;
          if (message.paused) textCadence.flushNext();
          if (textCadence.accept(performance.now(), view.complete)) {
            const legacy = legacyGaugeFrame(view, frameLayout);
            for (const listener of listeners) listener(legacy);
          }
          if (message.paused)
            for (const listener of listeners) listener({ type: "paused", tick: view.tick + 1 });
        } finally {
          worker.postMessage(
            { type: "returnFrame", epoch: view.epoch, buffer: message.buffer },
            { transfer: [message.buffer] },
          );
        }
      });
      if (delivered)
        delivered.catch(() => {
          for (const listener of listeners)
            listener({ type: "error", code: "sim.frame.reader", textKey: "sim.run.failed" });
        });
      return;
    }
    if (message && ["complete", "paused", "error"].includes(message.type))
      for (const listener of listeners) listener(message as SimWorkerMessage);
  });
  return {
    api,
    onMessage(listener) {
      listeners.add(listener);
      return () => listeners.delete(listener);
    },
    onFrame(listener) {
      frameListeners.add(listener);
      return () => frameListeners.delete(listener);
    },
    onLayout(listener) {
      layoutListeners.add(listener);
      if (layout) listener(layout);
      return () => layoutListeners.delete(listener);
    },
    dispose() {
      disposed = true;
      for (const reject of pendingPauses) reject(new Error("The simulator is disposed."));
      pendingPauses.clear();
      api[releaseProxy]();
      document.removeEventListener("visibilitychange", visibility);
      worker.terminate();
      listeners.clear();
      frameListeners.clear();
      layoutListeners.clear();
    },
  };
}
