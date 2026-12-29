import type { BoardSnapshot, LevelSpec, PartCatalog, PriceTable } from "@cogore/schema";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import queueFixture from "../../board/src/model/queue-v2.fixture.json";
import fixture from "../../schema/fixtures/visual-packet-v1.json";
import type { SimWorker } from "./api";
import { queueViewV1, queueViewV2 } from "./queue-view.fixture";

const state = vi.hoisted(() => {
  const memory = new WebAssembly.Memory({ initial: 16 });
  return {
    memory,
    displayVersion: undefined as number | undefined,
    receive: undefined as ((event: { data: unknown }) => void) | undefined,
    api: undefined as SimWorker | undefined,
    sessionLoad: vi.fn(async () => undefined as import("./lazy-labs").LabSession | undefined),
    lab: vi.fn(
      () => '{"kind":"tx","steps":[],"anomalies":[],"metrics":{},"pass":true,"complete":true}',
    ),
    native: {
      load: vi.fn(),
      set_board: vi.fn(() => "{}"),
      start: vi.fn(),
      epoch: vi.fn(() => 7),
      part_ids: vi.fn(() => ["source", "replica"]),
      connection_ids: vi.fn(() => ["replication"]),
      frame_ptr: vi.fn(() => 0),
      frame_len: vi.fn(() => new DataView(memory.buffer).getUint32(8, true)),
      step_binary: vi.fn((count: number) => {
        const view = new DataView(memory.buffer);
        const last = view.getUint32(28, true);
        if (count > 0) {
          view.setUint32(24, last, true);
          const density = view.getUint32(64 + 8 * 16 + 8, true);
          view.setFloat32(density + 8, 100 + last + count, true);
        }
        view.setUint32(28, last + count, true);
        view.setUint32(16, view.getUint32(16, true) + 1, true);
        return false;
      }),
      scrub_binary: vi.fn((tick: number) => {
        const view = new DataView(memory.buffer);
        view.setUint32(24, tick, true);
        view.setUint32(28, tick, true);
      }),
      run: vi.fn(() =>
        JSON.stringify({
          report: { ticksCompleted: 600 },
          timeline: {},
          visual: null,
          postmortem: [],
          hash: [],
        }),
      ),
      output: vi.fn(() => "{}"),
      inject: vi.fn(),
    },
  };
});
vi.mock("comlink", () => ({
  expose: (api: SimWorker) => {
    state.api = api;
  },
}));
vi.mock("./lazy-labs", async (load) => {
  const actual = await load<typeof import("./lazy-labs")>();
  return {
    ...actual,
    createLabCalls(...args: Parameters<typeof actual.createLabCalls>) {
      return { ...actual.createLabCalls(...args), session: state.sessionLoad };
    },
  };
});
vi.mock("../wasm/cogore_sim_wasm.js", () => ({
  default: vi.fn(async () => ({ memory: state.memory })),
  WasmSimulator: class {
    constructor() {
      // biome-ignore lint/correctness/noConstructorReturn: Share one inspected native mock.
      return state.native;
    }
  },
  sim_version: () => "1",
  get display_version() {
    return state.displayVersion === undefined ? undefined : () => state.displayVersion;
  },
  lab_json: state.lab,
}));

function workerApi(): SimWorker {
  if (!state.api) throw new Error("The test worker is not loaded.");
  return state.api;
}

beforeEach(async () => {
  vi.useFakeTimers();
  vi.clearAllMocks();
  state.displayVersion = undefined;
  state.sessionLoad.mockReset().mockResolvedValue(undefined);
  vi.resetModules();
  new Uint8Array(state.memory.buffer).set(fixture.bytes);
  new DataView(state.memory.buffer).setUint32(20, 1, true);
  vi.stubGlobal(
    "addEventListener",
    vi.fn((_type: string, handler: (event: { data: unknown }) => void) => {
      state.receive = handler;
    }),
  );
  vi.stubGlobal(
    "postMessage",
    vi.fn((message: { type: string; buffer?: ArrayBuffer }) => {
      if (message.type === "frame" && message.buffer)
        state.receive?.({ data: { type: "returnFrame", epoch: 7, buffer: message.buffer } });
    }),
  );
  await import("./worker");
  await state.api?.load(
    {
      time: { tickSeconds: 0.1 },
      traffic: { classes: [{ id: "events" }, { id: "writes" }] },
      targets: [],
    } as unknown as LevelSpec,
    {} as PriceTable,
    "1",
  );
});
afterEach(async () => {
  const paused = state.api?.pause();
  await vi.runAllTimersAsync();
  await paused;
  vi.useRealTimers();
  vi.unstubAllGlobals();
});

describe("worker run state", () => {
  it("loads and runs a normal board without calling a lab API", async () => {
    await state.api?.setBoard({
      parts: [],
      connections: [],
      zones: [],
    } as unknown as BoardSnapshot);
    await state.api?.run({ seed: "42" });
    expect(state.native.run).toHaveBeenCalledTimes(1);
    expect(state.lab).not.toHaveBeenCalled();
  });
  it("uses trusted par, answer and hints on the first step", () => {
    const options = {
      par: { costUsdMonth: 16, p99Ms: 70, parts: 1 },
      answer: { type: "choose" as const, option: "safe" },
      hintTier: 3,
    };
    state.api?.step(1, options);
    expect(JSON.parse(state.native.start.mock.calls[0]?.[0] ?? "null")).toEqual(options);
    state.api?.step(1, { hintTier: 0 });
    expect(state.native.start).toHaveBeenCalledTimes(1);
  });

  it("resumes unchanged options and starts again when options change", async () => {
    state.api?.start({ seed: "42", speed: 2 });
    await state.api?.pause();
    state.api?.start({ speed: 4 });
    expect(state.native.start).toHaveBeenCalledTimes(1);
    const paused = state.api?.pause();
    await vi.advanceTimersByTimeAsync(17);
    await paused;
    state.api?.start({ seed: "43" });
    expect(state.native.start).toHaveBeenCalledTimes(2);
    expect(JSON.parse(state.native.start.mock.calls[1]?.[0] ?? "null")).toEqual({ seed: "43" });
  });

  it("scrubs a completed run without starting a new run", async () => {
    await state.api?.run({ seed: "42" });
    expect((await state.api?.scrubTo(123))?.tick).toBe(123);
    expect(state.native.start).not.toHaveBeenCalled();
    expect(state.native.scrub_binary).toHaveBeenCalledWith(123);
  });
});

describe("binary live path", () => {
  it("sends a pending live frame before scrub can overwrite its native packet", async () => {
    const borrowed: ArrayBuffer[] = [];
    vi.mocked(globalThis.postMessage).mockImplementation((message) => {
      if (message.type === "frame") borrowed.push(message.buffer);
    });
    for (let index = 0; index < 4; index++) {
      state.api?.step(1);
      await vi.advanceTimersByTimeAsync(17);
    }
    expect(borrowed).toHaveLength(3);
    const liveTick = new DataView(state.memory.buffer).getUint32(28, true);
    const scrubbed = workerApi().scrubTo(0);
    await vi.advanceTimersByTimeAsync(17);
    expect(state.native.scrub_binary).not.toHaveBeenCalled();
    state.receive?.({ data: { type: "returnFrame", epoch: 7, buffer: borrowed[0] } });
    expect(borrowed).toHaveLength(4);
    const sent = borrowed[3];
    if (!sent) throw new Error("The pending frame was not sent.");
    expect(new DataView(sent).getUint32(28, true)).toBe(liveTick);
    expect((await scrubbed).tick).toBe(0);
    vi.mocked(globalThis.postMessage).mockImplementation((message) => {
      if (message.type === "frame")
        state.receive?.({ data: { type: "returnFrame", epoch: 7, buffer: message.buffer } });
    });
    for (const buffer of borrowed.slice(1))
      state.receive?.({ data: { type: "returnFrame", epoch: 7, buffer } });
  });

  it("rejects an old scrub when setBoard replaces its pending display", async () => {
    const borrowed: ArrayBuffer[] = [];
    vi.mocked(globalThis.postMessage).mockImplementation((message) => {
      if (message.type === "frame") borrowed.push(message.buffer);
    });
    for (let index = 0; index < 4; index++) {
      state.api?.step(1);
      await vi.advanceTimersByTimeAsync(17);
    }
    const scrubbed = workerApi().scrubTo(0);
    const rejected = expect(scrubbed).rejects.toThrow("run changed");
    await vi.advanceTimersByTimeAsync(17);
    await workerApi().setBoard({} as BoardSnapshot);
    await rejected;
    expect(state.native.scrub_binary).not.toHaveBeenCalled();
  });

  it("rejects a scrub queued just before a run replacement", async () => {
    state.api?.step(1);
    const scrubbed = workerApi().scrubTo(0);
    const rejected = expect(scrubbed).rejects.toThrow("run changed");
    await workerApi().setBoard({} as BoardSnapshot);
    await rejected;
    expect(state.native.scrub_binary).not.toHaveBeenCalled();
  });

  it("keeps pause pending until its final buffer returns, including when all three are borrowed", async () => {
    const borrowed: ArrayBuffer[] = [];
    vi.mocked(globalThis.postMessage).mockImplementation((message) => {
      if (message.type === "frame") borrowed.push(message.buffer);
    });
    state.api?.step(1);
    vi.advanceTimersByTime(17);
    state.api?.step(1);
    vi.advanceTimersByTime(17);
    state.api?.step(1);
    expect(borrowed).toHaveLength(3);
    let settled = false;
    const paused = workerApi()
      .pause()
      .then(() => {
        settled = true;
      });
    await vi.advanceTimersByTimeAsync(17);
    expect(settled).toBe(false);
    expect(borrowed).toHaveLength(3);
    const earlier = borrowed[0];
    if (!earlier) throw new Error("The first frame was not sent.");
    state.receive?.({ data: { type: "returnFrame", epoch: 6, buffer: earlier } });
    await Promise.resolve();
    expect(settled).toBe(false);
    expect(borrowed).toHaveLength(3);
    state.receive?.({ data: { type: "returnFrame", epoch: 7, buffer: earlier } });
    expect(borrowed).toHaveLength(4);
    await Promise.resolve();
    expect(settled).toBe(false);
    state.receive?.({ data: { type: "returnFrame", epoch: 7, buffer: borrowed[3] } });
    await paused;
    expect(settled).toBe(true);
    // Restore the normal reader return for cleanup.
    vi.mocked(globalThis.postMessage).mockImplementation((message) => {
      if (message.type === "frame")
        state.receive?.({ data: { type: "returnFrame", epoch: 7, buffer: message.buffer } });
    });
  });

  it.each(["load", "setBoard"])(
    "rejects a pending pause when %s replaces its run",
    async (action) => {
      state.api?.step(1);
      const pending = workerApi().pause();
      const rejected = expect(pending).rejects.toThrow("run changed");
      if (action === "setBoard") await state.api?.setBoard({} as BoardSnapshot);
      else
        await state.api?.load(
          {
            time: { tickSeconds: 0.1 },
            traffic: { classes: [] },
            targets: [],
          } as unknown as LevelSpec,
          {} as PriceTable,
          "1",
        );
      await rejected;
    },
  );

  it("acknowledges an unstarted pause without creating a binary frame", async () => {
    await state.api?.pause();
    expect(state.native.step_binary).not.toHaveBeenCalled();
    expect(vi.mocked(globalThis.postMessage).mock.lastCall?.[0]).toMatchObject({
      type: "paused",
      tick: 0,
    });
  });

  it("attaches the paused state to the final frame without advancing time", () => {
    state.api?.step(1);
    const calls = vi
      .mocked(globalThis.postMessage)
      .mock.calls.map((call) => call[0] as { type: string; paused?: boolean });
    expect(calls.some((call) => call.type === "paused")).toBe(false);
    expect(calls.find((call) => call.type === "frame")?.paused).toBe(true);
    state.api?.pause();
    expect(state.native.step_binary).toHaveBeenLastCalledWith(0, false);
    // The 60 Hz cap delays this final frame. No earlier paused control may escape.
    expect(
      vi.mocked(globalThis.postMessage).mock.calls.some((call) => call[0].type === "paused"),
    ).toBe(false);
    vi.advanceTimersByTime(17);
    expect(vi.mocked(globalThis.postMessage).mock.lastCall?.[0]).toMatchObject({
      type: "frame",
      paused: true,
    });
  });

  it("does not publish an old delayed frame after a board reset", async () => {
    state.api?.step(1);
    state.api?.step(1);
    const frames = () =>
      vi
        .mocked(globalThis.postMessage)
        .mock.calls.filter((call) => (call[0] as { type: string }).type === "frame").length;
    expect(frames()).toBe(1);
    await state.api?.setBoard({} as BoardSnapshot);
    vi.advanceTimersByTime(100);
    expect(frames()).toBe(1);
  });
  it("sends the latest complete rate window when three buffers were borrowed", () => {
    const frames: ArrayBuffer[] = [];
    vi.mocked(globalThis.postMessage).mockImplementation((message) => {
      if (message.type === "frame") frames.push(message.buffer);
    });
    for (let index = 0; index < 5; index++) {
      state.api?.step(1);
      vi.advanceTimersByTime(17);
    }
    expect(frames).toHaveLength(3);
    const native = new DataView(state.memory.buffer);
    const first = native.getUint32(24, true);
    const last = native.getUint32(28, true);
    const rateAt = native.getUint32(64 + 8 * 16 + 8, true) + 8;
    const rate = native.getFloat32(rateAt, true);
    state.receive?.({ data: { type: "returnFrame", epoch: 7, buffer: frames[0] } });
    expect(frames).toHaveLength(4);
    const sentBuffer = frames[3];
    if (!sentBuffer) throw new Error("The pending frame was not sent.");
    const sent = new DataView(sentBuffer);
    expect(sent.getUint32(24, true)).toBe(first);
    expect(sent.getUint32(28, true)).toBe(last);
    expect(sent.getFloat32(rateAt, true)).toBe(rate);
    vi.mocked(globalThis.postMessage).mockImplementation((message) => {
      if (message.type === "frame")
        state.receive?.({ data: { type: "returnFrame", epoch: 7, buffer: message.buffer } });
    });
    for (const buffer of frames.slice(1))
      state.receive?.({ data: { type: "returnFrame", epoch: 7, buffer } });
  });

  it("stops hidden-page ticks and resumes without replaying hidden time", () => {
    state.api?.start({ speed: 1 });
    vi.advanceTimersByTime(100);
    const before = state.native.step_binary.mock.calls.length;
    state.receive?.({ data: { type: "visibility", hidden: true } });
    vi.advanceTimersByTime(5000);
    expect(state.native.step_binary.mock.calls.length).toBe(before);
    state.receive?.({ data: { type: "visibility", hidden: false } });
    vi.advanceTimersByTime(100);
    const later = state.native.step_binary.mock.calls
      .slice(before)
      .reduce((sum, [count]) => sum + count, 0);
    expect(later).toBeLessThanOrEqual(1);
  });

  it("batches high-speed ticks below 60 frame messages per second with no JSON", () => {
    state.api?.start({ speed: 16 });
    const parse = vi.spyOn(JSON, "parse").mockImplementation(() => {
      throw new Error("JSON in tick");
    });
    const stringify = vi.spyOn(JSON, "stringify").mockImplementation(() => {
      throw new Error("JSON in tick");
    });
    try {
      vi.advanceTimersByTime(1000);
    } finally {
      parse.mockRestore();
      stringify.mockRestore();
    }
    const frames = vi
      .mocked(globalThis.postMessage)
      .mock.calls.filter((call) => (call[0] as { type: string }).type === "frame");
    expect(frames.length).toBeGreaterThan(50);
    expect(frames.length).toBeLessThanOrEqual(60);
    expect(
      state.native.step_binary.mock.calls.reduce((sum, [count]) => sum + count, 0),
    ).toBeGreaterThan(150);
    expect(state.native).not.toHaveProperty("step");
  });
});

it("rejects board lab overrides for run and start, then permits a valid call", async () => {
  const lab = { kind: "tx" } as NonNullable<LevelSpec["lab"]>;
  await expect(workerApi().run({ lab })).rejects.toThrow("no lab");
  expect(() => workerApi().start({ lab })).toThrow("no lab");
  expect(state.native.run).not.toHaveBeenCalled();
  expect(state.native.start).not.toHaveBeenCalled();
  await workerApi().run({});
  expect(state.native.run).toHaveBeenCalledTimes(1);
  workerApi().start({});
  expect(state.native.start).toHaveBeenCalledTimes(1);
});

it("a late lab load cannot replace a newer board or leave its native session live", async () => {
  let finish!: (session: import("./lazy-labs").LabSession) => void;
  state.sessionLoad.mockImplementationOnce(
    () =>
      new Promise((resolve) => {
        finish = resolve;
      }),
  );
  const level = {
    lab: { kind: "tx" },
    time: { tickSeconds: 0.1 },
    traffic: { classes: [{ id: "events" }, { id: "writes" }] },
    targets: [],
  } as unknown as LevelSpec;
  const old = workerApi().load(level, {} as PriceTable, "1");
  const failed = expect(old).rejects.toThrow("replaced");
  await vi.waitFor(() => expect(state.sessionLoad).toHaveBeenCalledTimes(1));
  await workerApi().load({ ...level, lab: null }, {} as PriceTable, "1");
  const session = { set_board: vi.fn(), input_json: vi.fn(), run: vi.fn(), free: vi.fn() };
  finish(session);
  await failed;
  expect(session.free).toHaveBeenCalledTimes(1);
  await workerApi().run({});
  expect(session.run).not.toHaveBeenCalled();
  expect(state.native.run).toHaveBeenCalledTimes(1);
});

it("converts an older sparse result without claiming the stored frame is final", async () => {
  state.native.run.mockReturnValueOnce(
    JSON.stringify({
      report: { ticksCompleted: 58 },
      postmortem: [],
      hash: [7],
      visual: null,
      timeline: {
        tickSeconds: 0.1,
        partIds: ["source", "replica"],
        connectionIds: ["replication"],
        classIds: ["events", "writes"],
        frames: [{ tick: 0 }, { tick: 50 }],
      },
    }),
  );
  const output = await workerApi().run({});
  expect(output.timeline.completedTicks).toBe(58);
  expect(output.timeline.frameCount).toBe(2);
  expect(output.timeline).not.toHaveProperty("frames");
  expect(output).not.toHaveProperty("visual");
  expect(output.finalFrame?.tick).toBe(57);
  expect(state.native.scrub_binary).toHaveBeenCalledWith(57);
  expect(output.hash).toEqual([7]);
});

it("uses the bounded native export before JSON reaches the worker", async () => {
  const expected = {
    report: { ticksCompleted: 58 },
    postmortem: [],
    hash: [9],
    timeline: {
      tickSeconds: 0.1,
      partIds: [],
      connectionIds: [],
      classIds: [],
      completedTicks: 58,
      frameCount: 2,
    },
    finalFrame: { tick: 57, connections: [] },
  };
  const host = state.native as typeof state.native & { run_summary?: (options: string) => string };
  host.run_summary = vi.fn(() => JSON.stringify(expected));
  try {
    expect(await workerApi().run({})).toEqual(expected);
    expect(host.run_summary).toHaveBeenCalledTimes(1);
    expect(host.run).not.toHaveBeenCalled();
    expect(host.scrub_binary).not.toHaveBeenCalled();
  } finally {
    delete host.run_summary;
  }
});

async function loadDisplayHost(version: number | undefined) {
  vi.resetModules();
  state.displayVersion = version;
  if (version === 1 || version === 2) new DataView(state.memory.buffer).setUint16(4, version, true);
  await import("./worker");
  return workerApi().load(
    {
      time: { tickSeconds: 0.1 },
      traffic: { classes: [{ id: "events" }, { id: "writes" }] },
      targets: [],
    } as unknown as LevelSpec,
    {} as PriceTable,
    "1",
  );
}

it("normalizes a frozen summary instead of returning its old gauge unchanged", async () => {
  const host = state.native as typeof state.native & { run_summary?: (options: string) => string };
  const expected = {
    report: { ticksCompleted: 1 },
    hash: [7],
    postmortem: [],
    timeline: {},
    finalFrame: { tick: 0, connections: [{ util: 1, latencyMsTenths: 1, queue: 2, cut: false }] },
  };
  host.run_summary = () => JSON.stringify(expected);
  try {
    const result = await workerApi().run({});
    expect(result.finalFrame?.connections[0]).toEqual({
      util: 1,
      latencyLog2: 4252,
      queue: 2,
      cut: false,
    });
    expect(result.report).toEqual(expected.report);
    expect(result.hash).toEqual(expected.hash);
    expect(result.finalFrame?.connections[0]).not.toHaveProperty("latencyMsTenths");
  } finally {
    delete host.run_summary;
  }
});

it("checks the v2 capability on binary output and recovers on the next valid call", async () => {
  await loadDisplayHost(2);
  new DataView(state.memory.buffer).setUint16(4, 1, true);
  expect(() => workerApi().step(1)).toThrow("display version");
  new DataView(state.memory.buffer).setUint16(4, 2, true);
  expect(() => workerApi().step(1)).not.toThrow();
  const result = await workerApi().scrubTo(1);
  expect(result.connections[0]).toHaveProperty("latencyLog2");
});

it("rejects mixed JSON gauges and then accepts a valid v2 result", async () => {
  await loadDisplayHost(2);
  const host = state.native as typeof state.native & { run_summary?: (options: string) => string };
  const result = {
    report: { ticksCompleted: 1 },
    hash: [3],
    postmortem: [],
    timeline: {},
    finalFrame: { tick: 0, connections: [{ util: 1, latencyLog2: 1623, queue: 2, cut: false }] },
  };
  host.run_summary = vi
    .fn()
    .mockReturnValueOnce(
      JSON.stringify({
        ...result,
        finalFrame: {
          ...result.finalFrame,
          connections: [{ ...result.finalFrame.connections[0], latencyMsTenths: 0 }],
        },
      }),
    )
    .mockReturnValue(JSON.stringify(result));
  try {
    await expect(workerApi().run({})).rejects.toThrow("display result");
    expect(await workerApi().run({})).toEqual(result);
  } finally {
    delete host.run_summary;
  }
});

it("rejects an unsupported display capability before creating a host", async () => {
  await expect(loadDisplayHost(3)).rejects.toThrow("Unsupported simulator display version");
});

describe("checked work queue commands", () => {
  function host(schema = 1) {
    const encoded = JSON.stringify(schema === 1 ? queueViewV1() : queueViewV2());
    return {
      set_board: vi.fn(() => "{}"),
      input_json: vi.fn(() => "{}"),
      run: state.native.run,
      free: vi.fn(),
      queue_start: vi.fn(() => encoded),
      queue_step: vi.fn(() => encoded),
      queue_finish: vi.fn(() => encoded),
      queue_scrub: vi.fn(() => encoded),
    };
  }
  async function loadQueue(schema = 1) {
    const session = host(schema);
    state.sessionLoad.mockResolvedValue(session);
    await workerApi().load(
      {
        lab: { kind: "workQueue", source: { schema } },
        given: { catalogVersion: queueFixture.catalog.version },
        traffic: { classes: [] },
      } as unknown as LevelSpec,
      {} as PriceTable,
      schema === 2 ? queueFixture.catalog.version : "1",
      schema === 2 ? (queueFixture.catalog as unknown as PartCatalog) : undefined,
    );
    return session;
  }
  it("keeps queue commands in one loaded native session and returns its epoch", async () => {
    const session = await loadQueue();
    const api = workerApi();
    const first = await api.queueStart({ seed: "18446744073709551615" });
    expect(session.queue_start).toHaveBeenCalledWith('{"seed":"18446744073709551615"}');
    expect(first.view.inputHash).toBe("a".repeat(64));
    expect((await api.queueStep(first.epoch, 256)).epoch).toBe(first.epoch);
    await api.queueFinish(first.epoch);
    await api.queueScrub(first.epoch, 0);
    expect(session.queue_step).toHaveBeenCalledWith(256);
    expect(session.queue_finish).toHaveBeenCalledOnce();
    expect(session.queue_scrub).toHaveBeenCalledWith(0);
    expect(state.lab).not.toHaveBeenCalled();
  });
  it("rejects invalid numbers before a WASM call can truncate or wrap them", async () => {
    const session = await loadQueue();
    const api = workerApi();
    const { epoch } = await api.queueStart({});
    for (const count of [0, -0, -1, 1.5, 257, 65537, NaN, Infinity])
      await expect(api.queueStep(epoch, count)).rejects.toThrow("integer");
    for (const cursor of [-0, -1, 1.5, 8193, 4294967296, NaN, Infinity])
      await expect(api.queueScrub(epoch, cursor)).rejects.toThrow("integer");
    expect(session.queue_step).not.toHaveBeenCalled();
    expect(session.queue_scrub).not.toHaveBeenCalled();
  });
  it("rejects old epochs after a new run, changed board, report run or level load", async () => {
    await loadQueue();
    const api = workerApi();
    let first = await api.queueStart({});
    const next = await api.queueStart({});
    expect(next.epoch).toBeGreaterThan(first.epoch);
    await expect(api.queueFinish(first.epoch)).rejects.toThrow("changed");
    first = next;
    await api.setBoard({ parts: [], connections: [], zones: [] } as unknown as BoardSnapshot);
    await expect(api.queueStep(first.epoch, 1)).rejects.toThrow("changed");
    first = await api.queueStart({});
    await api.run({});
    await expect(api.queueScrub(first.epoch, 0)).rejects.toThrow("changed");
    first = await api.queueStart({});
    await api.load(
      { traffic: { classes: [] }, time: { tickSeconds: 0.1 }, targets: [] } as unknown as LevelSpec,
      {} as PriceTable,
      "1",
    );
    await expect(api.queueFinish(first.epoch)).rejects.toThrow("changed");
    await expect(api.queueStart({})).rejects.toThrow("work queue stage");
  });
  it("a rejected replacement cannot expose the preceding successful queue run", async () => {
    const session = await loadQueue();
    const api = workerApi();
    const first = await api.queueStart({});
    session.queue_start.mockImplementationOnce(() => {
      throw new Error("invalid settings");
    });
    await expect(api.queueStart({})).rejects.toThrow("invalid settings");
    await expect(api.queueFinish(first.epoch)).rejects.toThrow("changed");
    expect(session.queue_finish).not.toHaveBeenCalled();
  });
  it("a new load cancels a queue start before it can use the previous stage", async () => {
    const session = await loadQueue();
    const api = workerApi();
    const stale = api.queueStart({});
    const load = api.load(
      { traffic: { classes: [] }, targets: [] } as unknown as LevelSpec,
      {} as PriceTable,
      "1",
    );
    await expect(stale).rejects.toThrow("changed");
    await load;
    expect(session.queue_start).not.toHaveBeenCalled();
  });
  it("a replaced board command cannot write into a later loaded stage", async () => {
    const old = await loadQueue();
    const api = workerApi();
    const board = api.setBoard({
      parts: [],
      connections: [],
      zones: [],
    } as unknown as BoardSnapshot);
    const next = host();
    state.sessionLoad.mockResolvedValue(next);
    const load = api.load(
      { lab: { kind: "workQueue", source: { schema: 1 } } } as unknown as LevelSpec,
      {} as PriceTable,
      "1",
    );
    await expect(board).rejects.toThrow("board changed");
    await load;
    expect(old.set_board).not.toHaveBeenCalled();
    expect(next.set_board).not.toHaveBeenCalled();
  });
  it("the latest of two pending starts owns the epoch", async () => {
    const session = await loadQueue();
    const api = workerApi();
    const first = api.queueStart({ seed: "1" });
    const second = api.queueStart({ seed: "2" });
    await expect(first).rejects.toThrow("changed");
    const current = await second;
    expect(session.queue_start).toHaveBeenCalledOnce();
    expect(session.queue_start).toHaveBeenCalledWith('{"seed":"2"}');
    await expect(api.queueFinish(current.epoch)).resolves.toHaveProperty("epoch", current.epoch);
  });
  it("does not fall back to the unbound lab API when the queue capability is absent", async () => {
    const session = host();
    const legacy = {
      set_board: session.set_board,
      input_json: session.input_json,
      run: session.run,
      free: session.free,
    };
    state.sessionLoad.mockResolvedValue(legacy);
    await workerApi().load(
      { lab: { kind: "workQueue", source: { schema: 1 } } } as unknown as LevelSpec,
      {} as PriceTable,
      "1",
    );
    await expect(workerApi().queueStart({})).rejects.toThrow("does not support");
    expect(state.lab).not.toHaveBeenCalled();
  });
  it("passes the exact trusted V2 subset to the lazy session and never core", async () => {
    state.native.load.mockClear();
    await loadQueue(2);
    expect(state.sessionLoad).toHaveBeenLastCalledWith(
      expect.stringContaining('"schema":2'),
      "{}",
      queueFixture.catalog.version,
      JSON.stringify(queueFixture.catalog),
    );
    expect(state.native.load).not.toHaveBeenCalled();
  });
  it("rejects missing or invalid V2 resources before a session or core load", async () => {
    const level = queueFixture.challenge.stages[0]!.level as unknown as LevelSpec;
    const valid = queueFixture.catalog as unknown as PartCatalog;
    const missingRole = structuredClone(valid);
    delete missingRole.parts["queue.timer"];
    const extraRole = structuredClone(valid);
    extraRole.parts["queue.work"] = extraRole.parts["queue.timer"]!;
    const badId = structuredClone(valid);
    badId.parts["queue.timer"]!.id = "queue.inbox";
    const tooLarge = structuredClone(valid);
    tooLarge.parts["queue.timer"]!.glyph = "x".repeat(65536);
    for (const catalog of [
      undefined,
      missingRole,
      extraRole,
      badId,
      { ...valid, version: "other" },
      tooLarge,
    ]) {
      state.native.load.mockClear();
      state.sessionLoad.mockClear();
      await expect(
        workerApi().load(level, {} as PriceTable, valid.version, catalog),
      ).rejects.toThrow();
      expect(state.sessionLoad).not.toHaveBeenCalled();
      expect(state.native.load).not.toHaveBeenCalled();
    }
    await expect(workerApi().load(level, {} as PriceTable, "other", valid)).rejects.toThrow(
      "source",
    );
  });
  it("cannot fall back to core or reuse an old queue when the V2 session is missing", async () => {
    const prior = await loadQueue();
    const level = queueFixture.challenge.stages[0]!.level as unknown as LevelSpec;
    state.sessionLoad.mockResolvedValue(undefined);
    state.native.load.mockClear();
    await expect(
      workerApi().load(
        level,
        {} as PriceTable,
        queueFixture.catalog.version,
        queueFixture.catalog as unknown as PartCatalog,
      ),
    ).rejects.toThrow("V2 queue catalog");
    expect(state.native.load).not.toHaveBeenCalled();
    expect(prior.free).toHaveBeenCalledOnce();
    await expect(workerApi().queueStart({})).rejects.toThrow("does not support");
    expect(prior.queue_start).not.toHaveBeenCalled();
  });
  it("selects V2 only from the loaded source and preserves its complete closures", async () => {
    const session = await loadQueue(2);
    const api = workerApi();
    const reply = await api.queueStart({});
    expect(reply.view).toEqual(queueViewV2());
    await expect(api.queueStep(reply.epoch, 1)).resolves.toHaveProperty(
      "view.result.modelVersion",
      "work-queue/2",
    );
    expect(session.queue_step).toHaveBeenCalledWith(1);
  });
  it("invalidates the epoch after a malformed or wrong-model native reply", async () => {
    for (const malformed of ["{}", JSON.stringify(queueViewV1())]) {
      const session = await loadQueue(2),
        api = workerApi();
      const reply = await api.queueStart({});
      session.queue_step.mockReturnValueOnce(malformed);
      await expect(api.queueStep(reply.epoch, 1)).rejects.toThrow();
      await expect(api.queueFinish(reply.epoch)).rejects.toThrow("changed");
      expect(session.queue_finish).not.toHaveBeenCalled();
    }
  });
});
