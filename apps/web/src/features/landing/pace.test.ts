import { describe, expect, it } from "vitest";
import { type Clock, createPace, isSoftwareRenderer, REST_MS } from "./pace";

/** A screen with a fixed refresh rate and a manual clock. */
function screen(hz: number) {
  let time = 1,
    id = 0;
  const frames = new Map<number, (now: number) => void>();
  const waits = new Map<number, { at: number; run: () => void }>();
  const clock: Clock = {
    now: () => time,
    frame: (run) => {
      frames.set(++id, run);
      return id;
    },
    cancelFrame: (key) => void frames.delete(key),
    wait: (run, ms) => {
      waits.set(++id, { at: time + ms, run });
      return id;
    },
    cancelWait: (key) => void waits.delete(key),
  };
  const run = (ms: number) => {
    for (const end = time + ms; time < end; ) {
      time += 1000 / hz;
      for (const [key, item] of [...waits])
        if (item.at <= time) {
          waits.delete(key);
          item.run();
        }
      const due = [...frames.values()];
      frames.clear();
      for (const call of due) call(time);
    }
  };
  return { clock, run, pending: () => frames.size + waits.size };
}

describe("pace of the home pictures", () => {
  it("draws at most 30 frames a second on each screen", () => {
    for (const hz of [60, 75, 90, 120, 144, 240]) {
      const view = screen(hz);
      let count = 0;
      const pace = createPace(
        () => {
          count++;
          return false;
        },
        6000,
        view.clock,
      );
      pace.setActive(true);
      view.run(10_000);
      expect(count, `${hz} Hz`).toBeLessThanOrEqual(301);
      expect(count, `${hz} Hz`).toBeGreaterThan(240);
    }
  });
  it("stops on a complete picture before the limit and then does no work", () => {
    const view = screen(60);
    let story = 0;
    const pace = createPace(
      (seconds) => {
        const before = story % 6;
        story += seconds;
        return before < 4 && story % 6 >= 4;
      },
      6000,
      view.clock,
    );
    pace.setActive(true);
    view.run(REST_MS);
    expect(pace.running).toBe(false);
    expect(view.pending()).toBe(0);
    expect(story % 6).toBeGreaterThanOrEqual(4);
    expect(story % 6).toBeLessThan(4.1);
  });
  it("stops at the limit even with no complete picture, and starts again on an act", () => {
    const view = screen(60);
    let count = 0;
    const pace = createPace(
      () => {
        count++;
        return false;
      },
      6000,
      view.clock,
    );
    pace.setActive(true);
    view.run(REST_MS - 1000);
    pace.wake();
    view.run(REST_MS - 1000);
    expect(pace.running).toBe(true);
    view.run(1100);
    expect(pace.running).toBe(false);
    pace.wake();
    expect(pace.running).toBe(true);
    pace.setActive(false);
    const at = count;
    pace.wake();
    view.run(1000);
    expect(count).toBe(at);
    expect(view.pending()).toBe(0);
  });
  it("knows the renderers that use the processor", () => {
    for (const name of [
      "ANGLE (Google, Vulkan 1.3.0 (SwiftShader Device (Subzero)), SwiftShader driver)",
      "llvmpipe (LLVM 19.1.7, 256 bits)",
      "ANGLE (Microsoft, Microsoft Basic Render Driver Direct3D11)",
    ])
      expect(isSoftwareRenderer(name)).toBe(true);
    expect(isSoftwareRenderer("ANGLE (Intel, Mesa Intel(R) Graphics (RPL-P), OpenGL ES 3.2)")).toBe(
      false,
    );
    expect(isSoftwareRenderer("Apple GPU")).toBe(false);
  });
});
