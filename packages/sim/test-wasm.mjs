import assert from "node:assert/strict";
import { spawnSync } from "node:child_process";
import { readdirSync, readFileSync } from "node:fs";
import { resolve } from "node:path";
import { fileURLToPath } from "node:url";
import { ProofReplay } from "./proof-replay.mjs";
import { extBlocks } from "./src/ext-blocks.ts";
import { frameSnapshot } from "./src/frame-adapter.ts";
import { readFrame } from "./src/packet.ts";

const moduleUrl =
  process.env.COGORE_WASM_JS ?? new URL("./wasm/cogore_sim_wasm.js", import.meta.url).href;
const core = await import(moduleUrl);
const { default: init, WasmSimulator } = core;
const prices = readFileSync(new URL("../content/prices/2026-10.json", import.meta.url), "utf8");
let labModule;
async function labs() {
  if (labModule) return labModule;
  // The held public checkpoint still has its old combined entry point.
  if (core.lab_json) return core;
  labModule = await import(new URL("./labs/cogore_sim_labs_wasm.js", moduleUrl).href);
  await labModule.default({
    module_or_path: readFileSync(new URL("./labs/cogore_sim_labs_wasm_bg.wasm", moduleUrl)),
  });
  assert.equal(labModule.sim_version(), core.sim_version());
  return labModule;
}

const root = fileURLToPath(new URL("../../", import.meta.url));
const toolchain = process.env.COGORE_RUST_TOOLCHAIN;
let fixtures;
if (process.env.COGORE_NATIVE_FIXTURES) {
  fixtures = JSON.parse(readFileSync(resolve(root, process.env.COGORE_NATIVE_FIXTURES), "utf8"));
} else {
  const native = spawnSync(
    "cargo",
    [
      ...(toolchain ? [`+${toolchain}`] : []),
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
      env: {
        ...process.env,
        COGORE_NATIVE_SUMMARIES: "1",
        CARGO_BUILD_JOBS: process.env.CARGO_BUILD_JOBS ?? "4",
      },
      maxBuffer: 256 * 1024 * 1024,
    },
  );
  if (native.status !== 0) throw new Error(native.stderr);
  fixtures = JSON.parse(native.stdout);
}
const wasmExports = await init({
  module_or_path: readFileSync(
    // A selected JS wrapper must load its own adjacent WASM by default.
    process.env.COGORE_WASM_FILE ??
      new URL("./cogore_sim_wasm_bg.wasm", new URL(moduleUrl, import.meta.url)),
  ),
});
const displayVersion = core.display_version ? core.display_version() : 1;
assert.ok(displayVersion === 1 || displayVersion === 2, "Unsupported host display version");
assert.equal(
  displayVersion,
  Number(process.env.COGORE_DISPLAY_VERSION ?? "2"),
  "The host display capability does not match the selected proof",
);
const replay = new ProofReplay(wasmExports.memory);
// The split build has a core module and an extended module. A level with a
// rarely used block runs only in the extended module; the core rejects it.
const split = typeof core.extended === "function";
const hosts = { core: { module: core, memory: wasmExports.memory, replay } };
if (split) {
  assert.equal(core.extended(), false, "The core module has the extended blocks.");
  const ext = await import(new URL("./ext/cogore_sim_ext_wasm.js", moduleUrl).href);
  const extExports = await ext.default({
    module_or_path: readFileSync(new URL("./ext/cogore_sim_ext_wasm_bg.wasm", moduleUrl)),
  });
  assert.equal(ext.extended(), true, "The extended module lacks the extended blocks.");
  assert.equal(ext.sim_version(), core.sim_version());
  assert.equal(ext.display_version(), displayVersion);
  hosts.ext = {
    module: ext,
    memory: extExports.memory,
    replay: new ProofReplay(extExports.memory),
  };
}
const extRejection = /extended simulator module/;
let extRuns = 0;
/** The host module for a level. The core must reject an extended level loudly. */
function hostFor(level, name) {
  if (!split || extBlocks(level).length === 0) return hosts.core;
  const probe = new WasmSimulator();
  try {
    assert.throws(
      () => probe.load(JSON.stringify(level), prices, "1"),
      extRejection,
      `${name}: core accepted an extended level`,
    );
  } finally {
    probe.free();
  }
  extRuns++;
  return hosts.ext;
}
function runBoard(host, options, proof = replay) {
  return JSON.parse(proof.run(host, options));
}
function boardOutput(host) {
  return JSON.parse(host.summary ? host.summary() : host.output());
}
for (const fixture of fixtures) {
  let wasm;
  if (fixture.input.level.lab || fixture.input.lab) {
    const module = await labs();
    wasm = JSON.parse(module.run_json(JSON.stringify(fixture.input), prices));
    if (module.WasmLabSession) {
      const host = new module.WasmLabSession(JSON.stringify(fixture.input.level), prices, "1");
      try {
        host.set_board(JSON.stringify(fixture.input.board));
        const { seed, answer, checkpoints, lab, par, options } = fixture.input;
        const encoded = JSON.stringify({ ...options, seed, answer, checkpoints, lab, par });
        assert.deepEqual(
          JSON.parse(host.input_json(encoded)),
          fixture.input,
          `${fixture.name}: native lab input`,
        );
        assert.deepEqual(
          JSON.parse(host.run(encoded)),
          wasm,
          `${fixture.name}: lazy session report`,
        );
        if (host.run_summary)
          assert.deepEqual(
            JSON.parse(host.run_summary(encoded)),
            fixture.summary,
            `${fixture.name}: bounded lab summary`,
          );
      } finally {
        host.free();
      }
    }
  } else {
    const selected = hostFor(fixture.input.level, fixture.name);
    const engine = new selected.module.WasmSimulator();
    try {
      engine.load(JSON.stringify(fixture.input.level), prices, "1");
      engine.set_board(JSON.stringify(fixture.input.board));
      const { seed, answer, checkpoints, lab, par, options } = fixture.input;
      const encoded = JSON.stringify({ ...options, seed, answer, checkpoints, lab, par });
      wasm = runBoard(engine, encoded, selected.replay);
      if (engine.run_summary) {
        assert.deepEqual(
          JSON.parse(engine.run_summary(encoded)),
          fixture.summary,
          `${fixture.name}: bounded board summary`,
        );
        assert.deepEqual(
          JSON.parse(engine.summary()),
          fixture.summary,
          `${fixture.name}: current summary`,
        );
      }
    } finally {
      engine.free();
    }
  }
  assert.deepEqual(
    wasm.report,
    fixture.output.report,
    `${fixture.name}: native/WASM report differs`,
  );
  assert.deepEqual(wasm.hash, fixture.output.hash, `${fixture.name}: native/WASM hash differs`);
}
for (const fixture of fixtures.filter(
  (fixture) => fixture.name.endsWith("-lab") || fixture.labOutput,
)) {
  const result = JSON.parse(
    (await labs()).lab_json(
      JSON.stringify({
        spec: fixture.input.lab ?? fixture.input.level.lab,
        seed: fixture.input.seed,
        events: fixture.input.level.events,
      }),
    ),
  );
  if (!fixture.labOutput) assert.equal(result.complete, true, `${fixture.name}: incomplete replay`);
  assert.ok(result.steps.length > 0, `${fixture.name}: missing replay steps`);
  if (fixture.labOutput)
    assert.deepEqual(result, fixture.labOutput, `${fixture.name}: native/WASM lab replay differs`);
}

// Policy checks must use the same authored input in each host control path.
for (const fixture of fixtures.filter((item) => item.tuneAudit)) {
  const selected = hostFor(fixture.input.level, fixture.name);
  const host = new selected.module.WasmSimulator();
  const { seed, answer, checkpoints, lab, par, options } = fixture.input;
  const runOptions = { ...options, seed, answer, checkpoints, lab, par };
  const replay = selected.replay;
  const runBoard = (target, encoded) => JSON.parse(replay.run(target, encoded));
  try {
    host.load(JSON.stringify(fixture.input.level), prices, "1");
    const check = JSON.parse(host.set_board(JSON.stringify(fixture.input.board)));
    assert.ok(
      check.limits.some((limit) => limit.textKey === "sim.limit.tuneControls" && !limit.pass),
    );
    const full = runBoard(host, JSON.stringify(runOptions));
    assert.deepEqual(full.report, fixture.output.report);
    for (const tick of [0, 7, fixture.input.level.time.ticks - 1]) {
      replay.scrub(host, tick);
      assert.deepEqual(boardOutput(host).hash, full.hash, `${fixture.name}: scrub cleared failure`);
    }
    assert.throws(
      () =>
        runBoard(
          host,
          JSON.stringify({ ...runOptions, checkpoints: [{ tick: 0, board: fixture.input.board }] }),
        ),
      /build window/,
    );
    host.start(JSON.stringify(runOptions));
    replay.step(host, 8, false);
    replay.scrub(host, 0);
    replay.step(host, fixture.input.level.time.ticks - 8, false);
    assert.deepEqual(boardOutput(host).report, full.report);
    assert.deepEqual(boardOutput(host).hash, full.hash);
    host.set_board(JSON.stringify(fixture.input.board));
    assert.throws(() => replay.scrub(host, 0), /Start a run first/);
  } finally {
    host.free();
  }
}

// Rates use physical attempts, independent of pulse samples and f32 packet rounding.
for (const fixture of fixtures.filter((item) => item.densityFrames)) {
  const selected = hostFor(fixture.input.level, fixture.name);
  const host = new selected.module.WasmSimulator();
  const replay = selected.replay;
  const wasmExports = { memory: selected.memory };
  try {
    host.load(JSON.stringify(fixture.input.level), prices, "1");
    host.set_board(JSON.stringify(fixture.input.board));
    for (const budget of [undefined, { globalPerSecond: 0, perConnectionPerSecond: 0 }]) {
      host.start(
        JSON.stringify({
          ...fixture.input.options,
          seed: fixture.input.seed,
          ...(budget ? { visualBudget: budget } : {}),
        }),
      );
      let done = 0;
      function rates() {
        const view = readFrame(
          new Uint8Array(wasmExports.memory.buffer, host.frame_ptr(), host.frame_len()).slice()
            .buffer,
          undefined,
          displayVersion,
        );
        const result = [];
        for (let i = 0; i < view.densities.count; i++) {
          const at = i * 16,
            bytes = view.densities.bytes;
          result.push([
            bytes.getUint16(at, true),
            bytes.getUint32(at + 4, true),
            bytes.getUint8(at + 2),
            bytes.getUint8(at + 3),
            bytes.getFloat32(at + 8, true),
          ]);
        }
        return { view, result };
      }
      const kinds = { read: 0, write: 1, stream: 2, event: 3, token: 4 };
      const outcomes = { ok: 0, retry: 1, error: 2, dropped: 3 };
      function expected(from, to) {
        const last = fixture.densityFrames[to - 1];
        return last.map((record, index) => [
          record.connection,
          record.class,
          kinds[record.kind],
          outcomes[record.outcome],
          Math.fround(
            fixture.densityFrames
              .slice(from, to)
              .reduce(
                (sum, frame) => sum + frame[index].rate * fixture.input.level.time.tickSeconds,
                0,
              ) /
              ((to - from) * fixture.input.level.time.tickSeconds),
          ),
        ]);
      }
      for (const count of [1, 7, fixture.densityFrames.length - 8]) {
        replay.step(host, count, false);
        const current = rates();
        assert.deepEqual(
          current.result,
          expected(done, done + count),
          `${fixture.name}: rate mean`,
        );
        assert.equal(current.view.firstTick, done);
        assert.equal(current.view.tick, done + count - 1);
        replay.step(host, 0, false);
        assert.deepEqual(rates().result, current.result, `${fixture.name}: pause rate`);
        assert.equal(rates().view.firstTick, done);
        done += count;
      }
      for (const tick of [0, 5, fixture.densityFrames.length - 1]) {
        replay.scrub(host, tick);
        assert.deepEqual(rates().result, expected(tick, tick + 1), `${fixture.name}: scrub rate`);
      }
      assert.deepEqual(boardOutput(host).hash, fixture.output.hash);
    }
  } finally {
    host.free();
  }
}

const reference = fixtures.find((fixture) => fixture.name === "reference");
const session = new WasmSimulator();
function copyFrame() {
  const buffer = new Uint8Array(
    wasmExports.memory.buffer,
    session.frame_ptr(),
    session.frame_len(),
  ).slice().buffer;
  const layout = {
    type: "layout",
    epoch: session.epoch(),
    revision: 1,
    partIds: session.part_ids(),
    connectionIds: session.connection_ids(),
    classIds: reference.input.level.traffic.classes.map((item) => item.id),
    targets: reference.input.level.targets,
  };
  const view = readFrame(buffer, layout, displayVersion);
  return { frame: frameSnapshot(view, layout), marks: view.pulses.count, view };
}
function step(count) {
  replay.step(session, count, false);
  return copyFrame();
}
function scrub(tick) {
  replay.scrub(session, tick);
  return copyFrame().frame;
}
session.load(
  JSON.stringify(reference.input.level),
  readFileSync(new URL("../content/prices/2026-10.json", import.meta.url), "utf8"),
  "1",
);
const check = JSON.parse(session.set_board(JSON.stringify(reference.input.board)));
assert.equal(check.valid, true);
assert.equal(check.costUsdMonth, 16);
session.start("{}");
const first = step(1);
assert.equal(first.frame.tick, 0);
assert.ok(first.marks > 0);
session.inject(JSON.stringify({ kind: "cut", at: 0.1, connection: "users-api", duration: null }));
const cut = step(1);
assert.equal(cut.frame.classes[0].errorRate, 1);
assert.equal(scrub(0).classes[0].errorRate, 0);
session.inject(JSON.stringify({ kind: "heal", at: 0.2, connection: "users-api" }));
const healed = step(1);
assert.equal(healed.frame.classes[0].errorRate, 0);
step(597);
const output = boardOutput(session);
assert.equal(output.report.ticksCompleted, 600);
assert.equal(output.report.pass, false);
const completed = runBoard(session, JSON.stringify({ timeline: false }));
assert.equal(completed.report.pass, true);
assert.equal(completed.timeline.frameCount ?? completed.timeline.frames.length, 0);
assert.equal(scrub(17).tick, 17);
assert.equal(scrub(599).tick, 599);
assert.deepEqual(boardOutput(session).report, completed.report);
session.start("{}");
const linkBase = step(1);
session.inject(
  JSON.stringify({
    kind: "link_latency",
    at: 0.1,
    connection: "users-api",
    ms: 200,
    duration: 0.2,
  }),
);
const delayed = step(1);
assert.ok(delayed.frame.classes[0].p99Ms > linkBase.frame.classes[0].p99Ms + 150);
assert.deepEqual(scrub(1), delayed.frame);
step(2);
const cleared = step(1);
assert.ok(cleared.frame.classes[0].p99Ms < delayed.frame.classes[0].p99Ms - 150);
session.start("{}");
const binaryComplete = replay.step(session, 3, false);
assert.equal(binaryComplete, false);
const binary = new DataView(wasmExports.memory.buffer, session.frame_ptr(), session.frame_len());
assert.equal(binary.getUint32(0, true), 0x31475643);
assert.equal(binary.getUint32(24, true), 0);
assert.equal(binary.getUint32(28, true), 2);
assert.equal(binary.getUint16(60, true), 9);
const pulseSection = 64 + 6 * 16;
assert.equal(binary.getUint16(pulseSection + 2, true), 16);
assert.ok(
  binary.getUint32(pulseSection + 4, true) > first.marks,
  "binary batch omitted earlier tick marks",
);
const frameBefore = scrub(1);
replay.scrub(session, 1);
const scrubPacket = new DataView(
  wasmExports.memory.buffer,
  session.frame_ptr(),
  session.frame_len(),
);
assert.equal(scrubPacket.getUint32(28, true), frameBefore.tick);
const classOffset = scrubPacket.getUint32(64 + 2 * 16 + 8, true);
assert.equal(scrubPacket.getFloat64(classOffset + 32, true), frameBefore.classes[0].p99Ms);
assert.deepEqual(
  session.part_ids(),
  reference.output.timeline.partIds.length
    ? reference.output.timeline.partIds
    : reference.input.board.parts.map((part) => part.id).sort(),
);
session.free();

// The loader rule and the core module agree on every level spec in the content.
let contentLevels = 0;
let contentExt = 0;
if (split) {
  const content = resolve(root, "packages/content");
  const files = [];
  const walk = (directory) => {
    for (const entry of readdirSync(directory, { withFileTypes: true })) {
      const path = resolve(directory, entry.name);
      if (entry.isDirectory()) walk(path);
      else if (entry.name.endsWith(".json")) files.push(path);
    }
  };
  for (const folder of ["levels", "challenges", "core", "concepts", "comparisons", "daily-reserve"])
    walk(resolve(content, folder));
  const specs = [];
  const collect = (value) => {
    if (Array.isArray(value)) value.forEach(collect);
    else if (value && typeof value === "object") {
      if (value.traffic && value.time && value.given) specs.push(value);
      Object.values(value).forEach(collect);
    }
  };
  for (const file of files.sort()) collect(JSON.parse(readFileSync(file, "utf8")));
  for (const spec of specs) {
    // Challenge stages get their identity from the pack. Any fixed value is valid here.
    const level = JSON.stringify({
      id: "stage",
      slug: "stage",
      world: "signal",
      order: 1,
      ...spec,
    });
    const full = new hosts.ext.module.WasmSimulator();
    try {
      full.load(level, prices, "1");
    } catch {
      continue;
    } finally {
      full.free();
    }
    contentLevels++;
    const probe = new WasmSimulator();
    try {
      if (extBlocks(spec).length === 0) probe.load(level, prices, "1");
      else {
        contentExt++;
        assert.throws(() => probe.load(level, prices, "1"), extRejection, `${spec.id}: core rule`);
      }
    } finally {
      probe.free();
    }
  }
  assert.ok(contentLevels > 500, "The content level scan found too few levels.");
}
console.log(
  `WASM checks passed: display v${displayVersion}, ${fixtures.length} native comparisons (${extRuns} in the extended module), ${contentLevels} content levels checked against the module rule (${contentExt} extended), load, board check, live steps, visuals, cut, heal, scrub, and report.`,
);

// A board lab override was once accepted by the direct core host. The native
// verifier rejects it. Invalid calls must not poison the next valid run.
if ((await labs()).WasmLabSession) {
  const board =
    fixtures.find((item) => item.name === "signal-01-ref") ??
    fixtures.find((item) => !item.input.level.lab);
  const lab = fixtures.find((item) => item.input.level.lab);
  const host = new WasmSimulator();
  try {
    assert.throws(() => host.load(JSON.stringify(lab.input.level), prices, "1"), /lab module/i);
    host.load(JSON.stringify(board.input.level), prices, "1");
    host.set_board(JSON.stringify(board.input.board));
    const wrong = JSON.stringify({ lab: lab.input.level.lab });
    assert.throws(() => runBoard(host, wrong), /lab/i);
    assert.throws(() => host.start(wrong), /lab/i);
    const { options, seed, answer, checkpoints, par } = board.input;
    const valid = JSON.stringify({ ...options, seed, answer, checkpoints, par });
    assert.deepEqual(runBoard(host, valid).hash, board.output.hash);
    host.start(valid);
    replay.step(host, 1, false);
    assert.ok(host.frame_len() > 0);
  } finally {
    host.free();
  }
}
