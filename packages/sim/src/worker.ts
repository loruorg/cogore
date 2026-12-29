import type {
  BoardSnapshot,
  DisplayVersion,
  LevelSpec,
  PartCatalog,
  PriceTable,
  SimOutput,
} from "@cogore/schema";
import { expose } from "comlink";
import * as coreModule from "../wasm/cogore_sim_wasm.js";
import init, { sim_version, type WasmSimulator } from "../wasm/cogore_sim_wasm.js";
import type {
  LabKind,
  LabResult,
  LiveOptions,
  RunOptions,
  SimEvent,
  SimOutputSummary,
  SimWorker,
  SimWorkerWireMessage,
  WorkQueueReply,
} from "./api";
import { SIM_MAX_SPEED, SIM_MIN_SPEED } from "./api";
import { FrameBufferPool } from "./buffer-pool";
import { needsExtModule } from "./ext-blocks";
import { frameSnapshot, normalizeDisplayFrame } from "./frame-adapter";
import { KeyframeCommands } from "./keyframe-commands";
import type { KeyframeHost } from "./keyframe-history";
import type { KeyframeLimits } from "./keyframe-store";
import { createLabCalls, type LabModule, type LabSession } from "./lazy-labs";
import { type FrameLayout, type ReturnFrameMessage, readFrame } from "./packet";
import { PacketAccess } from "./packet-access";
import type { PathPlaySession } from "./path-play";
import { hasPathPlay } from "./path-play-ids";
import { queueCatalogJson } from "./queue-catalog";
import { readQueueView } from "./queue-view";
import { installWasmCache } from "./wasm-cache";

// The ext and labs WASM load on first use; keep them for offline play (wasm-cache.ts).
installWasmCache();

let native: WasmSimulator | undefined;
let labSession: LabSession | undefined;
let pathSession: PathPlaySession | undefined;
let pathLoad: AbortController | undefined;
let loadGeneration = 0;
let loading: Promise<void> | undefined;
let displayVersion: DisplayVersion = 1;
let timer: ReturnType<typeof setTimeout> | undefined;
let speed = 1;
let tick = 0;
let active = false;
let hidden = false;
let started = false;
let complete = false;
let runOptions: RunOptions = {};
// The isolated worker build supplies every limit. Normal app builds leave
// this flag undefined until the complete host memory and timing gates pass.
type ReplayBuildMeta = ImportMeta & { env: { COGORE_REPLAY_LIMITS?: KeyframeLimits } };
const replayLimits = (import.meta as ReplayBuildMeta).env.COGORE_REPLAY_LIMITS;
let stored: KeyframeCommands | undefined;
let modelGeneration = 0;
let queueEpoch: number | undefined;
let storedTail: Promise<unknown> = Promise.resolve();
let storedLivePending = false;
function storedWork<T>(operation: () => T | Promise<T>): Promise<T> {
  const generation = modelGeneration;
  const check = () => {
    if (generation !== modelGeneration) throw new Error("The run changed during its command.");
  };
  const next = storedTail.then(async () => {
    check();
    const result = await operation();
    check();
    return result;
  });
  storedTail = next.then(
    () => undefined,
    () => undefined,
  );
  return next;
}
type HostModule = typeof coreModule;
type HostKind = "core" | "ext";
// The labs and extended modules load on first use. Name them in plain dynamic imports, not
// a file search: the bundler resolves them like the core import (also from the separate
// WASM folder of a release build, apps/web/astro.config.mjs) and stops when one is missing.
// A file search found nothing in a release build and shipped no labs or extended module.
const loadLabs = () =>
  import("../wasm/labs/cogore_sim_labs_wasm.js") as Promise<unknown> as Promise<LabModule>;
// The extended module has the same API and also simulates rarely used level
// blocks. Only a level that uses one loads it.
const loadExt = () =>
  import("../wasm/ext/cogore_sim_ext_wasm.js") as Promise<unknown> as Promise<HostModule>;
interface Host {
  native: WasmSimulator;
  memory: WebAssembly.Memory;
  displayVersion: DisplayVersion;
  stored?: KeyframeCommands;
}
const hosts = new Map<HostKind, Promise<Host>>();
const hostVersions = new Map<HostKind, string>();
let hostKind: HostKind = "core";
const labs = createLabCalls(
  loadLabs,
  sim_version,
  (coreModule as unknown as { lab_json?: (input: string) => string }).lab_json,
);

async function startHost(kind: HostKind): Promise<Host> {
  let module: HostModule = coreModule;
  if (kind === "ext") module = await loadExt();
  const output = await (kind === "core" ? init() : module.default());
  // An extended level may be the first load, before the core module starts.
  // Each started module must report the same simulator version.
  const simVersion = module.sim_version();
  for (const started of hostVersions.values())
    if (started !== simVersion) throw new Error("Simulator module versions do not match.");
  hostVersions.set(kind, simVersion);
  const capability = (module as unknown as { display_version?: unknown }).display_version;
  const version =
    capability === undefined ? 1 : typeof capability === "function" ? capability() : null;
  if (version !== 1 && version !== 2) throw new Error("Unsupported simulator display version.");
  const host: Host = {
    native: new module.WasmSimulator(),
    memory: output.memory,
    displayVersion: version,
  };
  const candidate = host.native as unknown as KeyframeHost;
  if (replayLimits && typeof candidate.keyframes_begin === "function")
    host.stored = new KeyframeCommands(candidate, host.memory, replayLimits);
  return host;
}

/** The module that the loaded level needs. A load selects it before this call. */
async function ready(): Promise<WasmSimulator> {
  const kind = hostKind;
  let pending = hosts.get(kind);
  if (!pending) {
    pending = startHost(kind);
    hosts.set(kind, pending);
    // A failed fetch of the lazy module may succeed at a later load.
    pending.catch(() => {
      if (kind === "ext" && hosts.get(kind) === pending) hosts.delete(kind);
    });
  }
  const host = await pending;
  if (kind !== hostKind) throw new Error("Level load was replaced by a later load.");
  native = host.native;
  memory = host.memory;
  displayVersion = host.displayVersion;
  stored = host.stored;
  return native;
}

function send(message: SimWorkerWireMessage, transfer: Transferable[] = []): void {
  globalThis.postMessage(message, { transfer });
}
/** Capability adapter for the fixed, older full-output WASM module. */
function summary(output: SimOutput | SimOutputSummary): SimOutputSummary {
  if ("finalFrame" in output)
    return { ...output, finalFrame: normalizeDisplayFrame(output.finalFrame, displayVersion) };
  const { report, postmortem, hash, timeline } = output;
  let finalFrame = timeline.frames?.at(-1) ?? null;
  if (
    !loadedLevel.lab &&
    report.ticksCompleted > 0 &&
    finalFrame?.tick !== report.ticksCompleted - 1
  ) {
    // The older host can store only each 50th frame on a large board.
    // Read its actual final tick before discarding the full export.
    binary().scrub_binary(report.ticksCompleted - 1);
    const finalLayout: FrameLayout = {
      type: "layout",
      epoch: binary().epoch(),
      revision: 1,
      partIds: binary().part_ids(),
      connectionIds: binary().connection_ids(),
      classIds: loadedLevel.traffic.classes.map((value) => value.id),
      targets: loadedLevel.targets,
    };
    const bytes = memory.buffer.slice(
      binary().frame_ptr(),
      binary().frame_ptr() + binary().frame_len(),
    );
    finalFrame = frameSnapshot(readFrame(bytes, finalLayout, displayVersion), finalLayout);
  } else finalFrame = normalizeDisplayFrame(finalFrame, displayVersion);
  return {
    report,
    postmortem,
    hash,
    timeline: {
      tickSeconds: timeline.tickSeconds,
      partIds: timeline.partIds,
      connectionIds: timeline.connectionIds,
      classIds: timeline.classIds,
      completedTicks: report.ticksCompleted,
      frameCount: timeline.frames?.length ?? 0,
    },
    finalFrame,
  };
}
interface LegacyOutputHost {
  run?(options: string): string;
  output?(): string;
}
function legacyRun(host: WasmSimulator, options: string): string {
  const legacy = host as unknown as LegacyOutputHost;
  if (!legacy.run) throw new Error("This simulator has no supported run result API.");
  return legacy.run(options);
}
function legacyOutput(host: WasmSimulator): string {
  const legacy = host as unknown as LegacyOutputHost;
  if (!legacy.output) throw new Error("This simulator has no supported run result API.");
  return legacy.output();
}
interface SummaryHost {
  run_summary?(options: string): string;
  summary?(): string;
}
function completedOutput(): SimOutputSummary {
  const host = native as WasmSimulator & SummaryHost;
  return summary(JSON.parse(host.summary ? host.summary() : legacyOutput(host)));
}

function stop(): void {
  if (timer !== undefined) clearTimeout(timer);
  timer = undefined;
  active = false;
}

interface BinaryHost {
  step_binary(count: number, missed: boolean): boolean;
  scrub_binary(tick: number): void;
  frame_ptr(): number;
  frame_len(): number;
  epoch(): number;
  part_ids(): string[];
  connection_ids(): string[];
}
function binary(): BinaryHost {
  return native as unknown as BinaryHost;
}
const buffers = new FrameBufferPool();
const packetAccess = new PacketAccess(() => publishFrame());
let memory: WebAssembly.Memory;
let loadedLevel: LevelSpec;
let loadedPrices = "";
let layout: FrameLayout | undefined;
let lastClock = 0;
let tickCredit = 0;
let lastPost = Number.NEGATIVE_INFINITY;
let publishTimer: ReturnType<typeof setTimeout> | undefined;
let pendingFrame = false;
let missedFrame = false;
let pendingPaused = false;
let displayGeneration = 0;
const displayDrains = new Set<{ resolve: () => void; reject: (error: Error) => void }>();
let pauseAck:
  | {
      promise: Promise<void>;
      resolve: () => void;
      reject: (error: Error) => void;
      epoch?: number;
      sequence?: number;
    }
  | undefined;
function cancelPause(): void {
  const prior = pauseAck;
  pauseAck = undefined;
  prior?.reject(new Error("The run changed before its pause frame was released."));
}
function cancelDisplayDrains(): void {
  displayGeneration++;
  for (const waiting of displayDrains)
    waiting.reject(new Error("The run changed before its display frame was sent."));
  displayDrains.clear();
}
function discardDisplay(): void {
  cancelPause();
  cancelDisplayDrains();
  if (publishTimer !== undefined) clearTimeout(publishTimer);
  publishTimer = undefined;
  pendingFrame = false;
  missedFrame = false;
  pendingPaused = false;
  layout = undefined;
}
function announceLayout(): void {
  cancelDisplayDrains();
  const host = binary();
  layout = {
    type: "layout",
    epoch: host.epoch(),
    revision: 1,
    partIds: host.part_ids(),
    connectionIds: host.connection_ids(),
    classIds: loadedLevel.traffic.classes.map((value) => value.id),
    targets: loadedLevel.targets,
  };
  buffers.reset(layout.epoch);
  lastPost = Number.NEGATIVE_INFINITY;
  if (publishTimer !== undefined) clearTimeout(publishTimer);
  publishTimer = undefined;
  pendingFrame = false;
  missedFrame = false;
  pendingPaused = false;
  send(layout);
}
function publishFrame(): void {
  publishTimer = undefined;
  if (!pendingFrame || packetAccess.writing) return;
  const wait = 1000 / 60 - (performance.now() - lastPost);
  if (wait > 0) {
    publishTimer = setTimeout(publishFrame, Math.ceil(wait));
    return;
  }
  const host = binary();
  // Check before taking a lifetime buffer. A rejected host cannot consume a loan.
  checkedHeader();
  const buffer = buffers.take();
  if (!buffer) {
    missedFrame = true;
    return;
  }
  new Uint8Array(buffer, 0, host.frame_len()).set(
    new Uint8Array(memory.buffer, host.frame_ptr(), host.frame_len()),
  );
  buffers.sent(buffer);
  pendingFrame = false;
  lastPost = performance.now();
  const paused = pendingPaused;
  pendingPaused = false;
  if (paused && pauseAck) {
    pauseAck.epoch = host.epoch();
    pauseAck.sequence = new DataView(buffer).getUint32(16, true);
  }
  send({ type: "frame", buffer, paused }, [buffer]);
  for (const waiting of displayDrains) waiting.resolve();
  displayDrains.clear();
}
/** A scrub shares the native packet area with live output. Send any pending
 * live packet before that area can hold a historical frame. */
function drainDisplay(): Promise<void> {
  if (!pendingFrame) return Promise.resolve();
  publishFrame();
  if (!pendingFrame) return Promise.resolve();
  return new Promise((resolve, reject) => displayDrains.add({ resolve, reject }));
}
globalThis.addEventListener(
  "message",
  (event: MessageEvent<ReturnFrameMessage | { type: "visibility"; hidden: boolean }>) => {
    if (event.data?.type === "visibility") {
      hidden = event.data.hidden;
      if (timer !== undefined) clearTimeout(timer);
      timer = undefined;
      if (!hidden && active) {
        lastClock = performance.now();
        schedule();
      }
      return;
    }
    if (event.data?.type === "returnFrame" && buffers.receive(event.data)) {
      if (
        pauseAck?.epoch === event.data.epoch &&
        pauseAck.sequence === new DataView(event.data.buffer).getUint32(16, true)
      ) {
        const acknowledged = pauseAck;
        pauseAck = undefined;
        acknowledged.resolve();
      }
      if (pendingFrame) publishFrame();
    }
  },
);
function advance(count: number): boolean {
  if (!native) throw new Error("Load a level first.");
  const wasComplete = complete;
  return commitAdvance(
    count,
    binary().step_binary(count, missedFrame || pendingFrame),
    wasComplete,
  );
}
function commitAdvance(
  count: number,
  finished: boolean,
  wasComplete: boolean,
  notify = true,
): boolean {
  complete = finished;
  if (complete && count > 0) pendingPaused = false;
  missedFrame = false;
  const view = checkedHeader();
  tick = view.getUint32(28, true) + 1;
  pendingFrame = true;
  publishFrame();
  if (complete) {
    stop();
    if (!wasComplete && notify) send({ type: "complete", output: completedOutput() });
  }
  return complete;
}

function checkedHeader(): DataView {
  const host = binary();
  const view = new DataView(memory.buffer, host.frame_ptr(), host.frame_len());
  if (view.byteLength < 64 || view.getUint16(4, true) !== displayVersion)
    throw new Error("Simulator display version does not match its capability.");
  return view;
}
async function advanceStored(count: number): Promise<boolean> {
  if (!stored) throw new Error("Stored replay is not enabled.");
  const commands = stored;
  const generation = modelGeneration;
  const wasComplete = complete;
  const finished = await packetAccess.write(async () => {
    const result = await commands.advance(count, "live", missedFrame || pendingFrame);
    if (generation !== modelGeneration) throw new Error("The run changed during its command.");
    return commitAdvance(count, result, wasComplete, false);
  });
  if (finished && !wasComplete) send({ type: "complete", output: completedOutput() });
  return finished;
}
function pauseCurrent(): Promise<void> {
  if (pauseAck) return pauseAck.promise;
  if (started && !loadedLevel.lab) {
    if (!layout) announceLayout();
    let resolve!: () => void;
    let reject!: (error: Error) => void;
    const promise = new Promise<void>((done, fail) => {
      resolve = done;
      reject = fail;
    });
    pauseAck = { promise, resolve, reject };
    pendingPaused = true;
    const failed = (error: unknown) => {
      pauseAck = undefined;
      reject(error instanceof Error ? error : new Error(String(error)));
    };
    try {
      if (stored) void advanceStored(0).catch(failed);
      else advance(0);
    } catch (error) {
      failed(error);
    }
    return promise;
  }
  send({ type: "paused", tick });
  return Promise.resolve();
}
function schedule(): void {
  if (!active || hidden || storedLivePending) return;
  timer = setTimeout(
    () => {
      try {
        const now = performance.now();
        tickCredit +=
          ((now - lastClock) * speed) / Math.min(100, loadedLevel.time.tickSeconds * 1000);
        lastClock = now;
        const count = Math.min(256, Math.floor(tickCredit));
        tickCredit -= count;
        if (stored && count > 0) {
          const generation = modelGeneration;
          storedLivePending = true;
          void storedWork(() => advanceStored(count)).then(
            () => {
              storedLivePending = false;
              schedule();
            },
            (error) => {
              storedLivePending = false;
              if (generation === modelGeneration) {
                stop();
                send({ type: "error", code: String(error), textKey: "sim.run.failed" });
              }
              schedule();
            },
          );
          return;
        }
        if (count > 0 && advance(count)) return;
        schedule();
      } catch (error) {
        stop();
        send({ type: "error", code: String(error), textKey: "sim.run.failed" });
      }
    },
    Math.ceil(1000 / 60),
  );
}

function queueHost(
  epoch: number,
): Required<Pick<LabSession, "queue_step" | "queue_finish" | "queue_scrub">> {
  if (loading || !Number.isSafeInteger(epoch) || epoch !== queueEpoch || epoch !== modelGeneration)
    throw new Error("The queue run changed. Start a new run.");
  if (!labSession?.queue_step || !labSession.queue_finish || !labSession.queue_scrub)
    throw new Error("This simulator does not support the queue model.");
  return labSession as Required<Pick<LabSession, "queue_step" | "queue_finish" | "queue_scrub">>;
}
function queueReply(epoch: number, encoded: string): WorkQueueReply {
  if (epoch !== queueEpoch || epoch !== modelGeneration)
    throw new Error("The queue run changed during its command.");
  try {
    return { epoch, view: readQueueView(encoded, loadedLevel) };
  } catch (error) {
    queueEpoch = undefined;
    throw error;
  }
}

const api: SimWorker = {
  async load(level: LevelSpec, prices: PriceTable, catalogVersion: string, catalog?: PartCatalog) {
    stop();
    discardDisplay();
    modelGeneration++;
    queueEpoch = undefined;
    const closed = stored?.close();
    const generation = ++loadGeneration;
    pathLoad?.abort();
    const controller = new AbortController();
    pathLoad = controller;
    pathSession?.dispose();
    pathSession = undefined;
    const current = (async () => {
      if (hasPathPlay(level.id)) {
        await closed;
        const { pathPlay } = await import("./path-play-builds");
        const candidate = await pathPlay.load(level.id, controller.signal);
        if (generation !== loadGeneration) {
          candidate.dispose();
          throw new Error("Level load was replaced by a later load.");
        }
        labSession?.free();
        labSession = undefined;
        pathSession = candidate;
        loadedLevel = level;
        loadedPrices = "";
        layout = undefined;
        tick = 0;
        started = false;
        complete = false;
        runOptions = {};
        return;
      }
      if (level.lab?.kind === "path") throw new Error("This Path level has no checked build.");
      // Decide once from the level spec. The core module rejects any extended block.
      hostKind = !level.lab && needsExtModule(level) ? "ext" : "core";
      const engine = await ready();
      await closed;
      if (generation !== loadGeneration)
        throw new Error("Level load was replaced by a later load.");
      const encodedLevel = JSON.stringify(level);
      const encodedPrices = JSON.stringify(prices);
      const queueV2 = level.lab?.kind === "workQueue" && level.lab.source.schema === 2;
      if (queueV2) {
        labSession?.free();
        labSession = undefined;
      }
      const queueCatalog = queueV2 ? queueCatalogJson(level, catalogVersion, catalog) : undefined;
      const nextLab = level.lab
        ? await labs.session(encodedLevel, encodedPrices, catalogVersion, queueCatalog)
        : undefined;
      if (queueV2 && !nextLab)
        throw new Error("This simulator does not support the V2 queue catalog.");
      if (generation !== loadGeneration) {
        nextLab?.free();
        throw new Error("Level load was replaced by a later load.");
      }
      // A legacy split module can use its matching core input builder. New
      // pairs construct lab inputs only inside the typed lazy session.
      if (!nextLab) engine.load(encodedLevel, encodedPrices, catalogVersion);
      labSession?.free();
      labSession = nextLab;
      loadedPrices = encodedPrices;
      loadedLevel = level;
      layout = undefined;
      tick = 0;
      started = false;
      complete = false;
      runOptions = {};
    })();
    loading = current;
    try {
      await current;
    } finally {
      if (loading === current) loading = undefined;
    }
  },
  async setBoard(board: BoardSnapshot) {
    const generation = loadGeneration;
    const model = ++modelGeneration;
    queueEpoch = undefined;
    const check = () => {
      if (generation !== loadGeneration || model !== modelGeneration)
        throw new Error("The board changed before its command completed.");
    };
    stop();
    discardDisplay();
    started = false;
    complete = false;
    runOptions = {};
    await loading;
    check();
    if (pathSession) {
      const checked = await pathSession.setBoard(board);
      check();
      return checked;
    }
    const engine = await ready();
    check();
    const replace = () => {
      check();
      return (labSession ?? engine).set_board(JSON.stringify(board));
    };
    if (stored) {
      const replaced = stored.replace(replace);
      return JSON.parse(await storedWork(() => replaced));
    }
    return JSON.parse(replace());
  },
  async run(options: RunOptions) {
    await loading;
    if (!loadedLevel) throw new Error("Load a level first.");
    if (!loadedLevel.lab && options.lab) throw new Error("This level has no lab.");
    const generation = loadGeneration;
    const model = ++modelGeneration;
    queueEpoch = undefined;
    stop();
    discardDisplay();
    started = false;
    complete = false;
    if (pathSession) {
      const output = await pathSession.run(options);
      if (generation !== loadGeneration || model !== modelGeneration)
        throw new Error("Run was replaced by a later load.");
      runOptions = { ...options };
      started = true;
      complete = true;
      tick = output.report.ticksCompleted;
      return output;
    }
    if (options.pathSelection !== undefined)
      throw new Error("This level does not accept Path controls.");
    const engine = await ready();
    const encodedOptions = JSON.stringify({ ...options, visual: false });
    let encodedOutput: string;
    if (stored && !loadedLevel.lab) {
      const commands = stored;
      const host = engine as WasmSimulator & {
        begin_summary(options: string): void;
        summary(): string;
      };
      const reset = commands.replace(() => host.begin_summary(encodedOptions), true);
      encodedOutput = await storedWork(async () => {
        await reset;
        await commands.advance(loadedLevel.time.ticks, "scored");
        return commands.serial(() => host.summary());
      });
    } else
      encodedOutput = labSession
        ? labSession.run_summary
          ? labSession.run_summary(encodedOptions)
          : labSession.run(encodedOptions)
        : loadedLevel.lab
          ? await labs.run(engine, encodedOptions, loadedPrices)
          : (engine as WasmSimulator & SummaryHost).run_summary
            ? (engine as WasmSimulator & Required<SummaryHost>).run_summary(encodedOptions)
            : legacyRun(engine, encodedOptions);
    const output = JSON.parse(encodedOutput) as SimOutput | SimOutputSummary;
    if (generation !== loadGeneration || model !== modelGeneration)
      throw new Error("Run was replaced by a later load.");
    runOptions = { ...options };
    started = true;
    complete = true;
    tick = output.report.ticksCompleted;
    return summary(output);
  },
  start(options: LiveOptions) {
    if (loading) throw new Error("Wait for the level to load.");
    if (!loadedLevel) throw new Error("Load a level first.");
    if (pathSession || loadedLevel.lab) throw new Error("Labs do not produce board frames.");
    if (options.lab || runOptions.lab) throw new Error("This level has no lab.");
    stop();
    cancelPause();
    if (!native) throw new Error("Load a level first.");
    const { speed: requestedSpeed, ...run } = options;
    if (requestedSpeed !== undefined && !Number.isFinite(requestedSpeed))
      throw new Error("Run speed must be finite.");
    speed = Math.max(SIM_MIN_SPEED, Math.min(SIM_MAX_SPEED, requestedSpeed ?? 1));
    if (stored) {
      const commands = stored;
      const engine = native;
      return storedWork(async () => {
        const nextOptions = { ...runOptions, ...run };
        if (!started || complete || JSON.stringify(nextOptions) !== JSON.stringify(runOptions)) {
          await commands.replace(() => engine.start(JSON.stringify(nextOptions)), true);
          runOptions = nextOptions;
          tick = 0;
          started = true;
          complete = false;
          announceLayout();
        }
        lastClock = performance.now();
        tickCredit = 0;
        pendingPaused = false;
        active = true;
        schedule();
      });
    }
    const nextOptions = { ...runOptions, ...run };
    if (!started || complete || JSON.stringify(nextOptions) !== JSON.stringify(runOptions)) {
      native.start(JSON.stringify(nextOptions));
      runOptions = nextOptions;
      tick = 0;
      started = true;
      complete = false;
      announceLayout();
    }
    lastClock = performance.now();
    tickCredit = 0;
    pendingPaused = false;
    active = true;
    schedule();
  },
  pause() {
    stop();
    return stored ? storedWork(pauseCurrent) : pauseCurrent();
  },
  step(count: number, options?: RunOptions) {
    if (loading) throw new Error("Wait for the level to load.");
    if (!loadedLevel) throw new Error("Load a level first.");
    if (pathSession || loadedLevel.lab) throw new Error("Labs do not produce board frames.");
    if (options?.lab || runOptions.lab) throw new Error("This level has no lab.");
    stop();
    cancelPause();
    if (!Number.isInteger(count) || count < 1 || count > 10_000)
      throw new Error("Step count is out of range.");
    if (!native) throw new Error("Load a level first.");
    if (stored) {
      const commands = stored;
      const engine = native;
      return storedWork(async () => {
        if (!started) {
          const selected = { ...options };
          await commands.replace(() => engine.start(JSON.stringify(selected)), true);
          runOptions = selected;
          started = true;
          announceLayout();
        }
        pendingPaused = true;
        await advanceStored(count);
      });
    }
    if (!started) {
      runOptions = { ...options };
      native.start(JSON.stringify(runOptions));
      started = true;
      announceLayout();
    }
    pendingPaused = true;
    advance(count);
  },
  setSpeed(value: number) {
    if (!Number.isFinite(value) || value < SIM_MIN_SPEED || value > SIM_MAX_SPEED)
      throw new Error("Run speed is out of range.");
    speed = value;
    if (active) {
      if (timer !== undefined) clearTimeout(timer);
      schedule();
    }
  },
  inject(event: SimEvent) {
    if (loadedLevel?.lab) throw new Error("Labs do not produce board frames.");
    if (!native) throw new Error("Load a level first.");
    if (stored) {
      const commands = stored;
      const engine = native;
      return storedWork(() => commands.serial(() => engine.inject(JSON.stringify(event))));
    }
    native.inject(JSON.stringify(event));
  },
  async scrubTo(requestedTick: number) {
    const generation = displayGeneration;
    const scrub = async () => {
      await loading;
      if (generation !== displayGeneration) throw new Error("The run changed before its scrub.");
      if (!loadedLevel) throw new Error("Load a level first.");
      if (loadedLevel.lab) throw new Error("Labs do not produce board frames.");
      await ready();
      await drainDisplay();
      if (generation !== displayGeneration) throw new Error("The run changed before its scrub.");
      return packetAccess.write(async () => {
        const bytes = stored ? await stored.scrub(requestedTick, complete) : undefined;
        if (generation !== displayGeneration) throw new Error("The run changed before its scrub.");
        if (!stored) binary().scrub_binary(requestedTick);
        if (!layout) announceLayout();
        const packet =
          bytes ??
          memory.buffer.slice(binary().frame_ptr(), binary().frame_ptr() + binary().frame_len());
        if (!layout) throw new Error("The simulator frame layout is missing.");
        return frameSnapshot(readFrame(packet, layout, displayVersion), layout);
      });
    };
    return stored ? storedWork(scrub) : scrub();
  },
  async queueStart(options: RunOptions) {
    const generation = loadGeneration;
    const model = ++modelGeneration;
    queueEpoch = undefined;
    await loading;
    if (generation !== loadGeneration || model !== modelGeneration)
      throw new Error("The queue run changed before it started.");
    if (loadedLevel?.lab?.kind !== "workQueue") throw new Error("Load a work queue stage first.");
    stop();
    discardDisplay();
    await ready();
    if (generation !== loadGeneration || model !== modelGeneration)
      throw new Error("The queue run changed before it started.");
    if (
      !labSession?.queue_start ||
      !labSession.queue_step ||
      !labSession.queue_finish ||
      !labSession.queue_scrub
    )
      throw new Error("This simulator does not support the queue model.");
    const encoded = labSession.queue_start(JSON.stringify(options));
    queueEpoch = model;
    return queueReply(model, encoded);
  },
  async queueStep(epoch, count) {
    if (!Number.isInteger(count) || count < 1 || count > 256)
      throw new Error("Queue step count must be an integer from 1 to 256.");
    return queueReply(epoch, queueHost(epoch).queue_step(count));
  },
  async queueFinish(epoch) {
    return queueReply(epoch, queueHost(epoch).queue_finish());
  },
  async queueScrub(epoch, cursor) {
    if (!Number.isInteger(cursor) || Object.is(cursor, -0) || cursor < 0 || cursor > 8192)
      throw new Error("Queue cursor must be an integer from 0 to 8192.");
    return queueReply(epoch, queueHost(epoch).queue_scrub(cursor));
  },
  async lab(kind: LabKind, input: unknown): Promise<LabResult> {
    await ready();
    if (!input || typeof input !== "object") throw new Error("Lab input must be an object.");
    const value = input as { spec?: object; seed?: string; events?: SimEvent[] };
    const spec = value.spec ?? input;
    return JSON.parse(
      await labs.lab(
        JSON.stringify({
          spec: { ...spec, kind },
          seed: value.seed ?? "1",
          events: value.events ?? [],
        }),
      ),
    ) as LabResult;
  },
};

expose(api);
