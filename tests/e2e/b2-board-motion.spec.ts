import { expect, type Page, test } from "@playwright/test";
import { ROLE } from "../../packages/board/src/render/node-state";
import { addNextPart } from "./support/a1-sandbox";
import { heatState, sceneShaderSamples } from "./support/a1-scene-shader";
import { addBoardPart, boardParts, clearBoardSelection } from "./support/boards";
import { observeRenderer } from "./support/renderer-worker";
import { webglPageOnly, webglRendererOnly } from "./support/webgl";

// An independent binary solve of the plan's CSS curve checks the shader's Newton solve.
function ease(t: number) {
  let low = 0,
    high = 1;
  for (let i = 0; i < 40; i++) {
    const u = (low + high) / 2;
    const x = 3 * (1 - u) ** 2 * u * 0.16 + 3 * (1 - u) * u ** 2 * 0.3 + u ** 3;
    if (x < t) low = u;
    else high = u;
  }
  return 1 - (1 - (low + high) / 2) ** 3;
}

test("the actual energy shader uses the specified curve and a 24 CSS pixel head", async ({
  page,
  browserName,
}, info) => {
  webglPageOnly(browserName);
  const times = [0, 14, 28, 70, 140, 210, 279, 280];
  const samples = await sceneShaderSamples(
    page,
    times.map((time) => ({
      time: time + 100,
      motion: [100, 280, 0, 128],
    })),
  );
  for (const [i, time] of times.entries())
    expect(samples[i]?.energy[0]).toBeCloseTo(ease(time / 280) * 128, 3);
  const widths = await sceneShaderSamples(
    page,
    [0.5, 1, 2].map((zoom) => ({
      zoom,
      time: 100,
      motion: [100, 280, 0, 128],
    })),
  );
  for (const [i, zoom] of [0.5, 1, 2].entries()) {
    const frame = widths[i];
    if (!frame) throw new Error("Missing frame");
    expect((frame.energy[1] ?? 0) * zoom).toBeCloseTo(24, 4);
    const x = 16 * zoom;
    const solid = Array.from(
      { length: 100 },
      (_, offset) => frame.row[(x + offset) * 4 + 1],
    ).filter((green) => green === 255).length;
    expect(solid).toBe(24);
    await info.attach(`head-zoom-${zoom}`, {
      body: Buffer.from(frame.image, "base64"),
      contentType: "image/png",
    });
  }
});

test("the trace endpoint fades for 200 ms and its final pixels equal reduced motion", async ({
  page,
  browserName,
}, info) => {
  webglPageOnly(browserName);
  const samples = await sceneShaderSamples(page, [
    ...[379, 380, 480, 580].map((time) => ({ time, motion: [100, 280, 0, 128] })),
    { time: 100, kind: 0, motion: [-1, 0, 0, 0], sameAs: 3 },
  ]);
  // Read inside the rounded cap, where route distance clamps to the exact endpoint.
  expect(samples.map((sample) => sample.row[145 * 4 + 1])).toEqual([255, 255, 128, 0, 0]);
  expect(samples[4]?.difference).toBe(0);
  await info.attach("energy-end", {
    body: Buffer.from(samples[3]?.image ?? "", "base64"),
    contentType: "image/png",
  });
});

test("the solder shader fills from the outer edge in 90 ms and has exact final pixels", async ({
  page,
  browserName,
}, info) => {
  webglPageOnly(browserName);
  const samples = await sceneShaderSamples(page, [
    ...[100, 145, 190].map((time) => ({ time, kind: 1, motion: [100, 90, 0, 0] })),
    { time: 100, kind: 0, motion: [-1, 0, 0, 0], sameAs: 2 },
  ]);
  const filled = samples.map(
    (frame) =>
      Array.from({ length: 128 }, (_, x) => frame.row[(x + 16) * 4]).filter((red) => red === 64)
        .length,
  );
  expect(filled).toEqual([0, 64, 128, 128]);
  expect(samples[3]?.difference).toBe(0);
  await info.attach("solder-half", {
    body: Buffer.from(samples[1]?.image ?? "", "base64"),
    contentType: "image/png",
  });
});

test("the heat shader follows 250 ms rise and 600 ms cooling with exact final pixels", async ({
  page,
  browserName,
}) => {
  webglPageOnly(browserName);
  // Heat lives in the state slot. The part body keeps its color. A busy trace brightens, the
  // halo of a hot part grows, and the part outline turns hot near full load.
  // Each case: cool, three quarters into the 250 ms rise, hot, hot with no motion (the same
  // pixels), a quarter into the 600 ms cooling (the same pixels as three quarters of the
  // rise) and cool again (the same pixels as the start).
  const heat = (role: number, item: { geometry: number[]; style: number[]; ink: number[] }) => {
    const shape = { ...item, owner: [0, role, 0, 0], motion: [-1, 0, 0, 0] };
    return sceneShaderSamples(page, [
      { ...shape, time: 100, state: heatState(0, 1, 100, 250) },
      { ...shape, time: 287.5, state: heatState(0, 1, 100, 250) },
      { ...shape, time: 350, state: heatState(0, 1, 100, 250) },
      { ...shape, time: 100, state: heatState(1, 1, 100, 0), sameAs: 2 },
      { ...shape, time: 500, state: heatState(1, 0, 350, 600), sameAs: 1 },
      { ...shape, time: 950, state: heatState(1, 0, 350, 600), sameAs: 0 },
    ]);
  };
  const box = [16, 16, 128, 48];
  // WebKit samples the texture at half precision. Use exact binary fractions for the input.
  const cool = [0.125, 0.25, 0.375, 1];
  // The trace mixes its ink toward the hot link color (0.9, 0.6, 0.4), up to 55 percent.
  const trace = await heat(ROLE.trace, {
    geometry: [16, 16, 144, 16],
    style: [0, 8, 0, 0],
    ink: cool,
  });
  for (const [i, hot] of [0.9, 0.6, 0.4].entries()) {
    const low = cool[i] ?? 0;
    const high = low + (hot - low) * 0.55;
    expect(trace[0]?.paint[i]).toBeCloseTo(low, 5);
    expect(trace[2]?.paint[i]).toBeCloseTo(high, 5);
    expect(trace[1]?.paint[i]).toBeGreaterThan(low);
    expect(trace[1]?.paint[i]).toBeLessThan(high);
  }
  // The halo is hidden on a cool part and has 70 percent alpha on a hot part.
  const glow = await heat(ROLE.glow, { geometry: box, style: [4, 12, 14, 0], ink: [1, 0, 0, 1] });
  expect(glow[0]?.row.filter((_, at) => at % 4 !== 3).every((value) => value === 0)).toBe(true);
  expect(glow[2]?.row.some((value, at) => at % 4 === 0 && value > 0)).toBe(true);
  expect(glow[2]?.paint[3]).toBeCloseTo(0.7, 5);
  expect(glow[1]?.paint[3]).toBeGreaterThan(0);
  expect(glow[1]?.paint[3]).toBeLessThan(0.7);
  // The outline mixes toward the hot meter color (1, 0, 0) above 80 percent heat.
  const edge = await heat(ROLE.edge, { geometry: box, style: [1, 4, 1, 0], ink: cool });
  for (const [i, hot] of [1, 0, 0].entries()) {
    const low = cool[i] ?? 0;
    expect(edge[0]?.paint[i]).toBeCloseTo(low, 5);
    expect(edge[2]?.paint[i]).toBeCloseTo(hot, 5);
    expect(Math.abs((edge[1]?.paint[i] ?? 0) - low)).toBeGreaterThan(0);
    expect(Math.abs((edge[1]?.paint[i] ?? 0) - low)).toBeLessThan(Math.abs(hot - low));
  }
  for (const samples of [trace, glow, edge])
    for (const i of [3, 4, 5]) expect(samples[i]?.difference).toBe(0);
});

test("a placed and connected board has the same settled pixels with reduced motion", async ({
  page,
  browserName,
}, info) => {
  webglRendererOnly(browserName);
  await observeRenderer(page);
  await page.goto("/sandbox");
  const board = page.getByRole("application", { name: "System board", exact: true });
  await expect(board).toHaveAttribute("data-renderer", "webgl");
  await addBoardPart(page, "API server");
  // A part added while another part is selected goes to its right and connects to it.
  await addNextPart(page, "Postgres");
  await boardParts(page, 2, 1);
  await clearBoardSelection(page);
  const canvas = board.locator("canvas");
  const settle = () =>
    canvas.evaluate(async () => {
      // Settled means no new draw for 400 ms. A count of frames alone can end early when a
      // busy machine delays the worker's next draw.
      let previous = window.rendererProof.stats.draws,
        changed = performance.now();
      const start = changed;
      while (performance.now() - changed < 400) {
        await new Promise<void>((resolve) => requestAnimationFrame(() => resolve()));
        if (window.rendererProof.stats.draws !== previous) changed = performance.now();
        previous = window.rendererProof.stats.draws;
        if (performance.now() - start > 6000) throw new Error("Board edit motion did not stop.");
      }
    });
  for (const colorScheme of ["dark", "light"] as const) {
    await page.emulateMedia({ colorScheme, reducedMotion: "no-preference" });
    await expect(board).toHaveAttribute("data-traffic", "paused");
    await settle();
    const normal = await canvas.screenshot();
    await page.emulateMedia({ reducedMotion: "reduce" });
    await expect(board).toHaveAttribute("data-traffic", "reduced");
    await settle();
    const reduced = await canvas.screenshot();
    await info.attach(`placed-${colorScheme}-normal`, { body: normal, contentType: "image/png" });
    await info.attach(`placed-${colorScheme}-reduced`, { body: reduced, contentType: "image/png" });
    // The settled boards match. WebKit at a 3x pixel ratio can shift a few edge pixels by a
    // color step or two between draws, so tiny noise is allowed, not a changed shape.
    const diff = await pixelDifference(page, normal, reduced);
    expect(diff.size).toBe(true);
    expect(diff.changed).toBeLessThanOrEqual(diff.total * 0.0001);
    expect(diff.maxStep).toBeLessThanOrEqual(8);
  }
});

/** Pixels that differ between two PNG screenshots, and the largest channel step. */
async function pixelDifference(page: Page, a: Buffer, b: Buffer) {
  return page.evaluate(
    async ([first, second]) => {
      const decode = async (data: string) =>
        createImageBitmap(await (await fetch(`data:image/png;base64,${data}`)).blob());
      const [left, right] = await Promise.all([decode(first), decode(second)]);
      const canvas = new OffscreenCanvas(left.width, left.height);
      const context = canvas.getContext("2d");
      if (!context) throw new Error("No 2D context for the pixel check.");
      context.drawImage(left, 0, 0);
      const one = context.getImageData(0, 0, left.width, left.height).data;
      context.clearRect(0, 0, left.width, left.height);
      context.drawImage(right, 0, 0);
      const two = context.getImageData(0, 0, left.width, left.height).data;
      let changed = 0,
        maxStep = 0;
      for (let i = 0; i < one.length; i += 4) {
        const step = Math.max(
          Math.abs((one[i] ?? 0) - (two[i] ?? 0)),
          Math.abs((one[i + 1] ?? 0) - (two[i + 1] ?? 0)),
          Math.abs((one[i + 2] ?? 0) - (two[i + 2] ?? 0)),
        );
        if (step) changed++;
        maxStep = Math.max(maxStep, step);
      }
      return {
        size: left.width === right.width && left.height === right.height,
        total: left.width * left.height,
        changed,
        maxStep,
      };
    },
    [a.toString("base64"), b.toString("base64")] as const,
  );
}
