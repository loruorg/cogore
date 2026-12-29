import type { boardView } from "@cogore/board";
import type { BoardSnapshot, SimOutputSummary, Span } from "@cogore/schema";
import {
  dispatchFrame,
  type FrameLayout,
  type FrameView,
  type RunOptions,
  type SimulatorClient,
} from "@cogore/sim";
import { frameMetrics } from "./frames";

type View = Pick<ReturnType<typeof boardView>, "trafficSource" | "trafficControl" | "metrics">;
interface Hooks {
  busy(value: boolean): void;
  error(message: string): void;
  report(output: SimOutputSummary | null, board: BoardSnapshot, current: () => boolean): void;
}

/** One worker owns both the scored check and live display. All API writes are ordered. */
export function homeLive(
  sim: SimulatorClient,
  view: View,
  options: RunOptions,
  hooks: Hooks,
  span?: Span,
) {
  let disposed = false,
    generation = 0,
    visible = true,
    prepared = false,
    running = false,
    starting = false,
    acceptedFrame = false;
  let layout: FrameLayout | undefined;
  let partIds: string[] = [];
  let work = Promise.resolve();
  const readers = new Set<(frame: FrameView, layout: FrameLayout) => void>();
  const current = (version: number) => !disposed && version === generation;
  const traffic = {
    onFrame(reader: (frame: FrameView, layout: FrameLayout) => void) {
      readers.add(reader);
      return () => readers.delete(reader);
    },
  };
  view.trafficSource(traffic, span);
  const clear = () => {
    running = starting = acceptedFrame = false;
    layout = undefined;
    partIds = [];
    view.trafficControl(false);
    // Remove marks from the former board immediately, before an async check.
    view.trafficSource(traffic, span);
  };
  const fail = (error: unknown, version: number) => {
    if (!current(version)) return;
    prepared = false;
    clear();
    hooks.error(error instanceof Error ? error.message : "The live test could not finish.");
    hooks.busy(false);
  };
  const enqueue = (version: number, action: () => Promise<void>) => {
    work = work.then(async () => {
      if (!current(version)) return;
      try {
        await action();
      } catch (error) {
        fail(error, version);
        if (current(version)) await sim.api.pause().catch(() => {});
      }
    });
    return work;
  };
  const resume = (version: number) =>
    enqueue(version, async () => {
      if (!prepared || !visible || running) return;
      starting = running = true;
      view.trafficControl(true);
      await sim.api.start({ ...options, timeline: false, visual: true, speed: 1 });
      if (current(version)) starting = false;
    });
  const removeLayout = sim.onLayout((next) => {
    if (!disposed && starting) {
      layout = next;
      partIds = [...next.partIds];
    }
  });
  const removeFrame = sim.onFrame((frame, nextLayout) => {
    acceptedFrame = false;
    if (disposed || !running || !visible || layout?.epoch !== nextLayout.epoch) return;
    const version = generation;
    return dispatchFrame(frame, nextLayout, readers, () => {
      if (!current(version) || !running || !visible || layout !== nextLayout) return;
      acceptedFrame = true;
      if (frame.complete) {
        // Readers must finish before a new run can replace the borrowed frame.
        running = false;
        view.trafficControl(false);
        void resume(version);
      }
    });
  });
  const removeMessage = sim.onMessage((event) => {
    if (disposed) return;
    if (event.type === "frame" && acceptedFrame && layout) {
      view.metrics(frameMetrics(event, partIds));
    } else if (event.type === "error" && running) {
      const version = ++generation;
      fail(new Error("The live test stopped. Change the board to try again."), version);
      void enqueue(version, async () => {
        await sim.api.pause();
      });
    }
  });
  return {
    check(board: BoardSnapshot) {
      if (disposed) return Promise.resolve();
      const version = ++generation;
      prepared = false;
      clear();
      hooks.busy(true);
      hooks.error("");
      const result = enqueue(version, async () => {
        await sim.api.pause();
        if (!current(version)) return;
        const check = await sim.api.setBoard(board);
        if (!current(version)) return;
        if (!check.valid) {
          hooks.report(null, board, () => current(version));
          hooks.error("Check the board connections and part limits.");
          hooks.busy(false);
          return;
        }
        const output = await sim.api.run({ ...options, timeline: true, visual: false });
        if (!current(version)) return;
        if (output.finalFrame) {
          const frame = output.finalFrame;
          view.metrics(
            new Map(
              output.timeline.partIds.flatMap((id, index) =>
                frame.parts[index] ? [[id, frame.parts[index]]] : [],
              ),
            ),
          );
        }
        prepared = true;
        hooks.report(output, board, () => current(version));
        hooks.busy(false);
      });
      // Do not await a new job from inside the ordered chain itself.
      void result.then(() => {
        if (current(version)) void resume(version);
      });
      return result;
    },
    visibility(value: boolean) {
      if (disposed || visible === value) return;
      visible = value;
      if (visible) void resume(generation);
      else {
        running = false;
        view.trafficControl(false);
        void enqueue(generation, async () => {
          // A queued resume can start between two rapid visibility changes.
          running = false;
          view.trafficControl(false);
          await sim.api.pause();
        });
      }
    },
    /** `pause: false` leaves the simulator running for a run that takes it over. */
    dispose(options: { pause?: boolean } = {}) {
      if (disposed) return;
      disposed = true;
      generation++;
      prepared = false;
      removeFrame();
      removeMessage();
      removeLayout();
      readers.clear();
      view.trafficSource(undefined);
      view.trafficControl(false);
      if (options.pause !== false) void sim.api.pause().catch(() => {});
    },
  };
}
