import assert from "node:assert/strict";
import { spawnSync } from "node:child_process";
import { cpSync, existsSync, mkdirSync, mkdtempSync, readFileSync, writeFileSync } from "node:fs";
import { createServer } from "node:http";
import { extname, resolve, sep } from "node:path";
import { fileURLToPath } from "node:url";
import { decodeLatencyNs } from "@cogore/schema/display-latency";
import { chromium, devices, firefox, webkit } from "@playwright/test";
import { extBlocks } from "./src/ext-blocks.ts";
import { normalizeDisplayFrame } from "./src/frame-adapter.ts";

const root = fileURLToPath(new URL("../../", import.meta.url));
const wasm = resolve(root, process.env.COGORE_WASM_DIR ?? "packages/sim/wasm");
const storedWorker = process.env.COGORE_STORED_WORKER === "1";
const displayVersion = Number(process.env.COGORE_DISPLAY_VERSION ?? "2");
const nativeDisplayVersion = Number(process.env.COGORE_NATIVE_DISPLAY_VERSION ?? "2");
assert.ok([1, 2].includes(displayVersion), "Select display version 1 or 2.");
assert.ok([1, 2].includes(nativeDisplayVersion), "Select native display version 1 or 2.");
assert.ok(
  existsSync(resolve(wasm, "labs/cogore_sim_labs_wasm.js")),
  "Build the split lab module first.",
);
const nativePath = process.env.COGORE_NATIVE_FIXTURES;
let fixtures;
if (nativePath) fixtures = JSON.parse(readFileSync(resolve(root, nativePath), "utf8"));
else {
  const native = spawnSync(
    "cargo",
    [
      ...(process.env.COGORE_RUST_TOOLCHAIN ? [`+${process.env.COGORE_RUST_TOOLCHAIN}`] : []),
      "run",
      "--quiet",
      "-p",
      "cogore-sim",
      "--example",
      "native_fixture",
    ],
    {
      cwd: root,
      encoding: "utf8",
      env: { ...process.env, COGORE_NATIVE_SUMMARIES: "1", CARGO_BUILD_JOBS: "4" },
      maxBuffer: 256 * 1024 * 1024,
    },
  );
  assert.equal(native.status, 0, native.stderr);
  fixtures = JSON.parse(native.stdout);
}
let gaugeFixture;
if (process.env.COGORE_GAUGE_FIXTURE)
  gaugeFixture = JSON.parse(readFileSync(resolve(root, process.env.COGORE_GAUGE_FIXTURE), "utf8"));
else {
  const native = spawnSync(
    "cargo",
    [
      ...(process.env.COGORE_RUST_TOOLCHAIN ? [`+${process.env.COGORE_RUST_TOOLCHAIN}`] : []),
      "run",
      "--quiet",
      "-p",
      "cogore-sim",
      "--example",
      "gauge_fixture",
    ],
    {
      cwd: root,
      encoding: "utf8",
      env: { ...process.env, CARGO_BUILD_JOBS: "4" },
      maxBuffer: 2 * 1024 * 1024,
    },
  );
  assert.equal(native.status, 0, native.stderr);
  gaugeFixture = JSON.parse(native.stdout);
}
assert.equal(gaugeFixture.displayVersion, 2, "The exact native ns fixture must be version 2.");
function nativeSummary(fixture) {
  return {
    ...fixture.summary,
    finalFrame: normalizeDisplayFrame(fixture.summary.finalFrame, nativeDisplayVersion),
  };
}
const reference = fixtures.find((fixture) => fixture.name === "reference");
// One native case for each extended block. Only these levels load the extended module.
const hasExt = existsSync(resolve(wasm, "ext/cogore_sim_ext_wasm.js"));
const extCases = [];
const extSeen = new Set();
for (const fixture of fixtures) {
  if (fixture.input.level.lab || fixture.input.lab) continue;
  const blocks = extBlocks(fixture.input.level);
  if (blocks.some((block) => !extSeen.has(block))) {
    for (const block of blocks) extSeen.add(block);
    extCases.push(fixture);
  }
}
const lab = fixtures.find((fixture) => fixture.name === "quorum-17-invariant");
assert.ok(reference && lab?.labOutput, "The native fixtures must include the invariant lab.");
const prices = JSON.parse(
  readFileSync(resolve(root, "packages/content/prices/2026-10.json"), "utf8"),
);
mkdirSync(resolve(root, ".local"), { recursive: true });
const directory = mkdtempSync(resolve(root, ".local/lab-worker-browser-"));
cpSync(resolve(root, "packages/sim/src"), resolve(directory, "src"), { recursive: true });
cpSync(
  resolve(root, "packages/schema/src/display-latency.ts"),
  resolve(directory, "display-latency.ts"),
);
cpSync(wasm, resolve(directory, "wasm"), { recursive: true });
if (storedWorker) {
  const wrapper = resolve(directory, "wasm/cogore_sim_wasm.js");
  writeFileSync(
    wrapper,
    `${readFileSync(wrapper, "utf8")}
// Prove the real worker routes every supported call through stored replay.
// This changes only the fixture copy; the candidate and frozen files stay fixed.
if (typeof WasmSimulator.prototype.keyframes_begin === 'function') {
  for (const name of ['run_summary','scrub_binary','step_binary']) {
    WasmSimulator.prototype[name] = function() {throw new Error('Legacy call in stored worker: '+name);};
  }
}
`,
  );
}
const comlink = resolve(root, "packages/sim/node_modules/comlink/dist/esm/comlink.mjs");
writeFileSync(
  resolve(directory, "index.html"),
  '<!doctype html><title>Lab worker test</title><script type="module" src="/main.ts"></script>',
);
writeFileSync(
  resolve(directory, "main.ts"),
  `
import { wrap } from ${JSON.stringify(comlink)};
import { readFrame } from './src/packet';
const worker = new Worker(new URL('./src/worker.ts', import.meta.url), { type: 'module' });
window.sim = wrap(worker);
window.frames = [];
window.holdFrames = false;
window.heldFrames = [];
window.returnHeld = (index) => {
  const loan = window.heldFrames[index];
  if (!loan) throw new Error('Unknown held frame.');
  window.heldFrames[index] = undefined;
  worker.postMessage({type:'returnFrame',epoch:loan.epoch,buffer:loan.buffer},[loan.buffer]);
};
worker.addEventListener('message', (event) => {
  if (event.data.type !== 'frame') return;
  const view = readFrame(event.data.buffer);
  const rates = [];
  for (let i=0; i<view.densities.count; i++) {
    const at=i*16, bytes=view.densities.bytes;
    rates.push([bytes.getUint16(at,true),bytes.getUint32(at+4,true),
      bytes.getUint8(at+2),bytes.getFloat32(at+8,true)]);
  }
  const latencyWords = Array.from({length:view.links.count}, (_,i) => view.links.bytes.getUint16(i*8+2,true));
  const transportNs = [];
  for (let i=0; i<view.pulses.count && transportNs.length<256; i++) {
    if (view.pulses.bytes.getUint16(i*16,true)===0)
      transportNs.push(1e9/view.pulses.bytes.getFloat32(i*16+8,true));
  }
  window.frames.push({version:view.version,epoch:view.epoch,firstTick:view.firstTick,tick:view.tick,time:view.time,rates,latencyWords,transportNs});
  if (window.holdFrames) {
    window.heldFrames.push({epoch:view.epoch,buffer:event.data.buffer,tick:view.tick});
    return;
  }
  worker.postMessage({type:'returnFrame',epoch:view.epoch,buffer:event.data.buffer},[event.data.buffer]);
});
window.closeSim = () => worker.terminate();
`,
);
writeFileSync(
  resolve(directory, "vite.config.mjs"),
  `export default ${JSON.stringify({
    root: directory,
    resolve: {
      alias: {
        comlink,
        "@cogore/schema/display-latency": resolve(directory, "display-latency.ts"),
        "@cogore/schema": resolve(root, "packages/schema/src/index.ts"),
        valibot: resolve(root, "packages/sim/node_modules/valibot/dist/index.mjs"),
      },
    },
    define: storedWorker
      ? {
          "import.meta.env.COGORE_REPLAY_LIMITS": JSON.stringify({
            maxFrameBytes: 4_000_000,
            maxStoredBytes: 128_000_000,
            maxPendingBytes: 4_000_000,
            maxFrames: 17_281,
          }),
        }
      : {},
    worker: { format: "es" },
    build: { outDir: resolve(directory, "dist"), emptyOutDir: true, minify: false },
  })};\n`,
);
const built = spawnSync(
  resolve(root, "node_modules/.bin/vite"),
  ["build", "--config", resolve(directory, "vite.config.mjs")],
  { cwd: root, encoding: "utf8" },
);
assert.equal(built.status, 0, `${built.stdout}\n${built.stderr}`);
const dist = resolve(directory, "dist");
const server = createServer((request, response) => {
  const url = new URL(request.url ?? "/", "http://localhost");
  const path = resolve(
    dist,
    `.${decodeURIComponent(url.pathname === "/" ? "/index.html" : url.pathname)}`,
  );
  if (!path.startsWith(`${dist}${sep}`) || !existsSync(path)) {
    response.writeHead(404).end();
    return;
  }
  response.setHeader(
    "Content-Type",
    { ".html": "text/html", ".js": "text/javascript", ".wasm": "application/wasm" }[
      extname(path)
    ] ?? "application/octet-stream",
  );
  response.setHeader("Cache-Control", "no-store");
  response.end(readFileSync(path));
});
await new Promise((done) => server.listen(0, "127.0.0.1", done));
const origin = `http://127.0.0.1:${server.address().port}`;
function options(input) {
  return {
    ...input.options,
    seed: input.seed,
    answer: input.answer,
    checkpoints: input.checkpoints,
    lab: input.lab,
    par: input.par,
  };
}
try {
  const profiles = [
    ["chromium", chromium, false],
    ["mobile-chromium", chromium, true],
    ["webkit", webkit, false],
    ["mobile-webkit", webkit, true],
    ["firefox", firefox, false],
  ];
  const selected = process.env.COGORE_WORKER_PROFILES?.split(",");
  if (selected)
    assert.ok(
      selected.length > 0 &&
        selected.every((name) => profiles.some((profile) => profile[0] === name)),
      "Select known worker browser profiles.",
    );
  for (const [name, browserType, mobile] of profiles) {
    if (selected && !selected.includes(name)) continue;
    const browser = await browserType.launch();
    try {
      const context = await browser.newContext(
        mobile ? devices[name === "mobile-webkit" ? "iPhone 13" : "Pixel 5"] : {},
      );
      const requests = [];
      const errors = [];
      context.on("request", (request) => requests.push(request.url()));
      const page = await context.newPage();
      page.on("pageerror", (error) => errors.push(error.message));
      await page.goto(origin);
      await page.waitForFunction(() => !!window.sim);
      const boardResult = await page.evaluate(
        async ({ fixture, prices, options }) => {
          await window.sim.load(fixture.input.level, prices, "1");
          await window.sim.setBoard(fixture.input.board);
          return window.sim.run(options);
        },
        { fixture: reference, prices, options: options(reference.input) },
      );
      assert.deepEqual(boardResult.report, reference.output.report, `${name}: board report`);
      assert.deepEqual(boardResult.hash, reference.output.hash, `${name}: board hash`);
      assert.ok(!("frames" in boardResult.timeline), `${name}: history must not be in a summary`);
      assert.ok(!("visual" in boardResult), `${name}: marks must not be in a summary`);
      if (reference.summary)
        assert.deepEqual(boardResult, nativeSummary(reference), `${name}: native board summary`);
      assert.equal(
        requests.filter((url) => url.includes("cogore_sim_labs_wasm")).length,
        0,
        `${name}: ordinary board loaded labs`,
      );
      assert.equal(
        requests.filter((url) => url.includes("cogore_sim_ext_wasm")).length,
        0,
        `${name}: ordinary board loaded the extended module`,
      );
      const powerCases = fixtures.filter((fixture) => fixture.name.startsWith("power-"));
      if (powerCases.length > 0 || process.env.COGORE_REQUIRE_POWER === "1")
        assert.equal(powerCases.length, 6, "All six power-domain cases are required.");
      for (const fixture of powerCases) {
        const ticks = [...new Set([0, 10, 20, fixture.input.level.time.ticks - 1, 5, 15, 0])];
        const actual = await page.evaluate(
          async ({ fixture, prices, options, ticks }) => {
            await window.sim.load(fixture.input.level, prices, "1");
            await window.sim.setBoard(fixture.input.board);
            const output = await window.sim.run(options);
            const frames = [];
            for (const tick of ticks) frames.push(await window.sim.scrubTo(tick));
            await window.sim.setBoard(fixture.input.board);
            await window.sim.step(15, options);
            await window.sim.pause();
            const first = await window.sim.scrubTo(0);
            const restored = await window.sim.scrubTo(14);
            const rerun = await window.sim.run(options);
            return { output, frames, first, restored, rerun };
          },
          { fixture, prices, options: options(fixture.input), ticks },
        );
        assert.deepEqual(
          actual.output,
          nativeSummary(fixture),
          `${name}: ${fixture.name} worker summary`,
        );
        assert.deepEqual(
          actual.rerun,
          nativeSummary(fixture),
          `${name}: ${fixture.name} run after scrub`,
        );
        for (let index = 0; index < ticks.length; index++)
          assert.deepEqual(
            actual.frames[index],
            normalizeDisplayFrame(
              fixture.output.timeline.frames[ticks[index]],
              nativeDisplayVersion,
            ),
            `${name}: ${fixture.name} frame ${ticks[index]}`,
          );
        assert.deepEqual(
          actual.first,
          normalizeDisplayFrame(fixture.output.timeline.frames[0], nativeDisplayVersion),
          `${name}: ${fixture.name} first live frame`,
        );
        assert.deepEqual(
          actual.restored,
          normalizeDisplayFrame(fixture.output.timeline.frames[14], nativeDisplayVersion),
          `${name}: ${fixture.name} restored live frame`,
        );
      }
      if (powerCases.length > 0)
        console.log(
          `${name}: six power-domain worker cases matched native summaries, repeated runs, and live/backward/forward scrub frames.`,
        );
      const gauge = await page.evaluate(
        async ({ fixture, prices, options }) => {
          await window.sim.load(fixture.input.level, prices, "1");
          await window.sim.setBoard(fixture.input.board);
          window.frames = [];
          await window.sim.step(60, options);
          await window.sim.pause();
          const first = await window.sim.scrubTo(0);
          const final = await window.sim.scrubTo(59);
          const packets = window.frames.slice();
          window.frames = [];
          await window.sim.setBoard(fixture.input.board);
          const output = await window.sim.run(options);
          return { first, final, packets, output };
        },
        { fixture: gaugeFixture, prices, options: options(gaugeFixture.input) },
      );
      const expectedGaugeFrame = (frame) => {
        if (displayVersion === 2) return frame;
        // This fixture's link latencies are all below one legacy 0.1-ms unit.
        for (const link of frame.connections)
          assert.ok(decodeLatencyNs(link.latencyLog2, 2) < 100000);
        return {
          ...frame,
          connections: frame.connections.map((link) => ({ ...link, latencyLog2: 0 })),
        };
      };
      assert.deepEqual(
        gauge.first,
        expectedGaugeFrame(gaugeFixture.firstFrame),
        `${name}: exact first gauge frame`,
      );
      assert.deepEqual(
        gauge.final,
        expectedGaugeFrame(gaugeFixture.summary.finalFrame),
        `${name}: exact final gauge frame`,
      );
      assert.deepEqual(
        gauge.output,
        {
          ...gaugeFixture.summary,
          finalFrame: expectedGaugeFrame(gaugeFixture.summary.finalFrame),
        },
        `${name}: exact gauge report/hash/summary`,
      );
      assert.ok(gauge.packets.length > 0, `${name}: real gauge packet`);
      assert.ok(
        gauge.packets.every((frame) => frame.version === displayVersion),
        `${name}: declared packet version`,
      );
      const transported = gauge.packets.flatMap((frame) => frame.transportNs);
      assert.ok(transported.length > 0, `${name}: real transport pulse`);
      for (const ns of transported)
        assert.ok(
          Math.abs(ns - (displayVersion === 2 ? 80 : 1000)) < 0.01,
          `${name}: visual transport floor`,
        );
      if (displayVersion === 2) {
        const ns = decodeLatencyNs(gauge.final.connections[0].latencyLog2, 2);
        assert.ok(Math.abs(ns - 80) / 80 < 0.01, `${name}: 80-ns frame round trip`);
      } else
        assert.equal(
          gauge.final.connections[0].latencyLog2,
          0,
          `${name}: old precision is explicit`,
        );
      const density = fixtures.find((item) => item.name === "density-retry-wave");
      assert.ok(density, "The density fixture is required.");
      const measured = await page.evaluate(
        async ({ fixture, prices, options }) => {
          await window.sim.load(fixture.input.level, prices, "1");
          await window.sim.setBoard(fixture.input.board);
          window.frames = [];
          await window.sim.step(10, {
            ...options,
            visualBudget: { globalPerSecond: 0, perConnectionPerSecond: 0 },
          });
          await window.sim.pause();
          return window.frames.at(-1);
        },
        { fixture: density, prices, options: options(density.input) },
      );
      const kinds = { read: 0, write: 1, stream: 2, event: 3, token: 4 };
      const expectedRates = density.densityFrames[9].map((record, index) => [
        record.connection,
        record.class,
        kinds[record.kind],
        Math.fround(
          density.densityFrames.slice(0, 10).reduce((sum, frame) => sum + frame[index].rate, 0) /
            10,
        ),
      ]);
      assert.equal(measured.firstTick, 0, `${name}: pause window start`);
      assert.equal(measured.tick, 9, `${name}: pause window end`);
      assert.equal(measured.time, 1, `${name}: simulation time`);
      assert.deepEqual(measured.rates, expectedRates, `${name}: actual attempts/s`);
      await page.evaluate(
        async ({ fixture, prices }) => {
          await window.sim.load(fixture.input.level, prices, "1");
          await window.sim.setBoard(fixture.input.board);
          window.frames = [];
          window.heldFrames = [];
          window.holdFrames = true;
        },
        { fixture: reference, prices },
      );
      for (let count = 1; count <= 3; count++) {
        await page.evaluate((run) => window.sim.step(1, run), options(reference.input));
        await page.waitForFunction((expected) => window.heldFrames.length === expected, count);
      }
      const resetLoans = await page.evaluate(
        async ({ fixture, prices, options }) => {
          const original = window.heldFrames.map((loan) =>
            Array.from(new Uint8Array(loan.buffer, 0, 64)),
          );
          const counts = [];
          for (let reset = 0; reset < 12; reset++) {
            await window.sim.load(fixture.input.level, prices, "1");
            await window.sim.setBoard(fixture.input.board);
            await window.sim.step(1, options);
            // The step reply follows its synchronous publication attempt.
            counts.push(window.frames.length);
          }
          window.pauseDone = false;
          window.heldPause = window.sim.pause().then(() => {
            window.pauseDone = true;
          });
          await window.sim.setSpeed(1);
          return {
            counts,
            paused: window.pauseDone,
            original,
            retained: window.heldFrames.map((loan) =>
              Array.from(new Uint8Array(loan.buffer, 0, 64)),
            ),
          };
        },
        { fixture: reference, prices, options: options(reference.input) },
      );
      assert.deepEqual(resetLoans.counts, Array(12).fill(3), `${name}: lifetime buffer bound`);
      assert.equal(resetLoans.paused, false, `${name}: pause waits for a returned buffer`);
      assert.deepEqual(resetLoans.retained, resetLoans.original, `${name}: old loans stay intact`);
      await page.evaluate(() => {
        window.holdFrames = false;
        window.returnHeld(2);
      });
      await page.waitForFunction(() => window.pauseDone);
      const resumed = await page.evaluate(async () => {
        await window.heldPause;
        window.returnHeld(0);
        window.returnHeld(1);
        await window.sim.setSpeed(1);
        return window.frames;
      });
      assert.equal(resumed.length, 4, `${name}: one returned old loan releases the final frame`);
      assert.notEqual(resumed[0].epoch, resumed[3].epoch, `${name}: resumed epoch`);
      assert.equal(resumed[3].tick, 0, `${name}: latest board frame`);
      const tune = fixtures.find((item) => item.name === "quorum-08-pinning-bypass");
      assert.ok(tune, "The Tune path fixture is required.");
      const policy = await page.evaluate(
        async ({ fixture, prices, options }) => {
          await window.sim.load(fixture.input.level, prices, "1");
          const check = await window.sim.setBoard(fixture.input.board);
          const output = await window.sim.run(options);
          const scrub = await window.sim.scrubTo(5);
          let checkpointError = "";
          try {
            await window.sim.run({
              ...options,
              checkpoints: [{ tick: 0, board: fixture.input.board }],
            });
          } catch (error) {
            checkpointError = String(error);
          }
          return { check, output, scrub, checkpointError };
        },
        { fixture: tune, prices, options: options(tune.input) },
      );
      assert.ok(
        policy.check.limits.some(
          (limit) => limit.textKey === "sim.limit.tuneControls" && !limit.pass,
        ),
        `${name}: setBoard policy`,
      );
      assert.deepEqual(policy.output.report, tune.output.report, `${name}: Tune report`);
      assert.deepEqual(policy.output.hash, tune.output.hash, `${name}: Tune hash`);
      assert.equal(policy.scrub.tick, 5, `${name}: Tune scrub`);
      assert.match(policy.checkpointError, /build window/, `${name}: Tune checkpoint`);
      for (const fixture of fixtures.filter((item) => item.name.startsWith("scale-20-"))) {
        const isolation = await page.evaluate(
          async ({ fixture, prices, options }) => {
            await window.sim.load(fixture.input.level, prices, "1");
            await window.sim.setBoard(fixture.input.board);
            const output = await window.sim.run(options);
            const scrub = await window.sim.scrubTo(5);
            return { output, tick: scrub.tick };
          },
          { fixture, prices, options: options(fixture.input) },
        );
        assert.deepEqual(
          isolation.output,
          nativeSummary(fixture),
          `${name}:${fixture.name}: isolation`,
        );
        assert.equal(isolation.tick, 5, `${name}:${fixture.name}: isolation scrub`);
      }
      const ordered = await page.evaluate(
        async ({ fixture, prices, options }) => {
          await window.sim.load(fixture.input.level, prices, "1");
          await window.sim.setBoard(fixture.input.board);
          const stepping = window.sim.step(80, options);
          const paused = window.sim.pause();
          await stepping;
          await paused;
          const before = await window.sim.scrubTo(79);
          const historical = window.sim.scrubTo(49);
          const next = window.sim.step(1);
          await historical;
          await next;
          await window.sim.pause();
          const after = await window.sim.scrubTo(80);
          await window.sim.setBoard(fixture.input.board);
          await window.sim.step(1, options);
          await window.sim.inject({
            kind: "cut",
            at: 0.1,
            connection: "users-api",
            duration: null,
          });
          await window.sim.step(1);
          const cut = await window.sim.scrubTo(1);
          const initial = await window.sim.scrubTo(0);
          await window.sim.inject({ kind: "heal", at: 0.2, connection: "users-api" });
          await window.sim.step(1);
          const healed = await window.sim.scrubTo(2);
          const cutAgain = await window.sim.scrubTo(1);
          return { before: before.tick, after: after.tick, cut, initial, healed, cutAgain };
        },
        { fixture: reference, prices, options: options(reference.input) },
      );
      assert.equal(ordered.before, 79, `${name}: pause after pending stored steps`);
      assert.equal(ordered.after, 80, `${name}: next step after historical recovery`);
      assert.equal(ordered.cut.classes[0].errorRate, 1, `${name}: injected cut`);
      assert.equal(ordered.initial.classes[0].errorRate, 0, `${name}: frame before injection`);
      assert.equal(ordered.healed.classes[0].errorRate, 0, `${name}: injected heal`);
      assert.deepEqual(
        ordered.cutAgain,
        ordered.cut,
        `${name}: injected event survives old keyframe`,
      );
      // Hold the first actual lazy module request. A newer normal-board load
      // must complete without waiting for that old lab request.
      let releaseLab;
      let reachedLab;
      const labHeld = new Promise((resolve) => {
        reachedLab = resolve;
      });
      const labRelease = new Promise((resolve) => {
        releaseLab = resolve;
      });
      await context.route("**/*cogore_sim_labs_wasm*.js", async (route) => {
        reachedLab();
        await labRelease;
        await route.continue();
      });
      await page.evaluate(
        ({ fixture, prices }) => {
          window.oldLabLoad = window.sim.load(fixture.input.level, prices, "1").then(
            () => "unexpected success",
            (error) => String(error),
          );
        },
        { fixture: lab, prices },
      );
      await labHeld;
      const afterLoadRace = await page.evaluate(
        async ({ fixture, prices, options }) => {
          await window.sim.load(fixture.input.level, prices, "1");
          await window.sim.setBoard(fixture.input.board);
          return window.sim.run(options);
        },
        { fixture: reference, prices, options: options(reference.input) },
      );
      releaseLab();
      assert.match(
        await page.evaluate(() => window.oldLabLoad),
        /replaced/,
        `${name}: stale lab load`,
      );
      assert.deepEqual(afterLoadRace.hash, reference.output.hash, `${name}: board after load race`);
      await context.unroute("**/*cogore_sim_labs_wasm*.js");
      const [replay, report] = await page.evaluate(
        async ({ fixture, prices, options }) => {
          await window.sim.load(fixture.input.level, prices, "1");
          await window.sim.setBoard(fixture.input.board);
          return Promise.all([
            window.sim.lab("tx", {
              spec: fixture.input.lab,
              seed: fixture.input.seed,
              events: fixture.input.level.events,
            }),
            window.sim.run(options),
          ]);
        },
        { fixture: lab, prices, options: options(lab.input) },
      );
      assert.deepEqual(replay, lab.labOutput, `${name}: native replay`);
      assert.deepEqual(report.report, lab.output.report, `${name}: native lab report`);
      assert.deepEqual(report.hash, lab.output.hash, `${name}: native lab hash`);
      if (lab.summary) assert.deepEqual(report, nativeSummary(lab), `${name}: native lab summary`);
      assert.equal(report.finalFrame, null, `${name}: a lab has no board frame`);
      const labRequests = requests.filter((url) => url.includes("cogore_sim_labs_wasm"));
      assert.equal(
        labRequests.filter((url) => url.endsWith(".js")).length,
        1,
        `${name}: lab JS request count`,
      );
      assert.equal(
        labRequests.filter((url) => url.endsWith(".wasm")).length,
        1,
        `${name}: lab WASM request count`,
      );
      if (hasExt) {
        for (const fixture of [...extCases, reference]) {
          const result = await page.evaluate(
            async ({ fixture, prices, options }) => {
              await window.sim.load(fixture.input.level, prices, "1");
              await window.sim.setBoard(fixture.input.board);
              return window.sim.run(options);
            },
            { fixture, prices, options: options(fixture.input) },
          );
          assert.deepEqual(result.report, fixture.output.report, `${name}: ${fixture.name} report`);
          assert.deepEqual(result.hash, fixture.output.hash, `${name}: ${fixture.name} hash`);
        }
        const extRequests = requests.filter((url) => url.includes("cogore_sim_ext_wasm"));
        assert.equal(
          extRequests.filter((url) => url.endsWith(".js")).length,
          1,
          `${name}: extended JS request count`,
        );
        assert.equal(
          extRequests.filter((url) => url.endsWith(".wasm")).length,
          1,
          `${name}: extended WASM request count`,
        );
        // A fresh worker whose first level is extended must not fetch the core WASM.
        const firstPage = await context.newPage();
        const firstRequests = [];
        firstPage.on("request", (request) => firstRequests.push(request.url()));
        firstPage.on("pageerror", (error) => errors.push(error.message));
        await firstPage.goto(origin);
        await firstPage.waitForFunction(() => !!window.sim);
        const first = extCases[0];
        const firstResult = await firstPage.evaluate(
          async ({ fixture, prices, options }) => {
            await window.sim.load(fixture.input.level, prices, "1");
            await window.sim.setBoard(fixture.input.board);
            return window.sim.run(options);
          },
          { fixture: first, prices, options: options(first.input) },
        );
        assert.deepEqual(firstResult.hash, first.output.hash, `${name}: first extended level`);
        assert.equal(
          firstRequests.filter((url) => /cogore_sim_wasm_bg[^/]*\.wasm/.test(url)).length,
          0,
          `${name}: an extended first level fetched the core WASM`,
        );
        await firstPage.evaluate(() => window.closeSim());
        await firstPage.close();
        console.log(
          `${name}: ${extCases.length} extended cases (${[...extSeen].join(", ")}) matched native in one extended module load; the next core level matched; a first extended level needs no core WASM.`,
        );
      }
      assert.deepEqual(errors, [], `${name}: browser errors`);
      await page.evaluate(() => window.closeSim());
      console.log(
        `${name}: three lifetime buffers across resets, attempts/s, pause, Tune setBoard/run/scrub/checkpoint matched; normal board did not load labs; concurrent replay/report used one lab load and matched native.`,
      );
    } finally {
      await browser.close();
    }
  }
} finally {
  await new Promise((done) => server.close(done));
}
console.log(`Isolated browser files: ${directory}`);
