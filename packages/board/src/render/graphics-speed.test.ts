import { afterEach, beforeEach, expect, it, vi } from "vitest";
import { fastGraphics } from "./graphics-speed";

/** A WebGL context that needs `times[n]` ms for the n-th draw. The last time repeats. */
function context(times: number[], lost = false) {
  let draws = 0,
    ready = 0;
  const known: Record<string, unknown> = {
    TIMEOUT_EXPIRED: 1,
    WAIT_FAILED: 2,
    CONDITION_SATISFIED: 3,
    LINK_STATUS: 4,
    getExtension: () => null,
    getProgramParameter: () => true,
    isContextLost: () => lost,
    drawArrays: () => {
      ready = performance.now() + (times[Math.min(draws++, times.length - 1)] ?? 0);
    },
    clientWaitSync: () => (performance.now() >= ready ? 3 : 1),
  };
  const gl = new Proxy(known, {
    get: (target, name) => (String(name) in target ? target[String(name)] : () => ({})),
  }) as unknown as WebGL2RenderingContext;
  return { gl, draws: () => draws };
}
const measure = async (gl: WebGL2RenderingContext) => {
  const answer = fastGraphics(gl);
  await vi.advanceTimersByTimeAsync(10_000);
  return answer;
};
beforeEach(() => vi.useFakeTimers({ toFake: ["setTimeout", "performance"] }));
afterEach(() => vi.useRealTimers());

it("accepts graphics hardware after the first quick draw", async () => {
  const { gl, draws } = context([4]);
  expect(await measure(gl)).toBe(true);
  expect(draws()).toBe(1);
});
it("does not count the setup of the first draw", async () => {
  expect(await measure(context([70, 6]).gl)).toBe(true);
});
it("refuses WebGL that the processor draws", async () => {
  const { gl, draws } = context([60, 35]);
  expect(await measure(gl)).toBe(false);
  expect(draws()).toBe(4);
});
it("refuses a renderer that never answers or lost its context", async () => {
  expect(await measure(context([Infinity]).gl)).toBe(false);
  expect(await measure(context([1], true).gl)).toBe(false);
});
