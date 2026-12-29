import { type BoardModel, roots, simulationSnapshot } from "@cogore/board";
import {
  type BoardSnapshot,
  type LevelSpec,
  LevelSpecSchema,
  type Limits,
  type Target,
  type TimeSpec,
  type Traffic,
  type TrafficClass,
} from "@cogore/schema";
import { safeParse } from "valibot";

export type SandboxSettings = {
  version: 1;
  seed: string;
  time: TimeSpec;
  traffic: Traffic;
  limits: Limits;
  targets: Target[];
};

export function trafficClass(id: string, from: string): TrafficClass {
  return {
    id,
    from,
    dataset: null,
    destinations: [],
    rate: { base: 100, curve: "flat", spikeAt: null, factor: null, duration: null, points: [] },
    reqBytes: 600,
    respBytes: 4000,
    readRatio: 1,
    personalized: false,
    query: null,
    retention: null,
    jobs: null,
    saga: null,
    keys: null,
    priority: 0,
    inputTokens: 0,
    outputTokens: 0,
  };
}

export function defaultSettings(model: BoardModel): SandboxSettings {
  const from =
    simulationSnapshot(model.doc).parts.find(
      (part) => model.catalog.get(part.type)?.behaviour === "client",
    )?.id ?? "";
  return {
    version: 1,
    seed: "1",
    time: { ticks: 600, tickSeconds: 0.1 },
    traffic: { classes: [trafficClass("requests", from)], primaryClass: "requests" },
    limits: {
      budgetUsdPerMonth: null,
      hosts: null,
      allowedParts: [],
      bannedParts: [],
      maxParts: null,
      regions: [],
      managedServices: null,
      maxEdits: null,
    },
    targets: [],
  };
}

export function sandboxLevel(settings: SandboxSettings, board: BoardSnapshot): LevelSpec {
  return {
    id: "sandbox-01",
    slug: "sandbox",
    world: "signal",
    order: 1,
    type: "build",
    difficulty: 1,
    concepts: ["sandbox"],
    priceTable: board.priceTable,
    simVersion: "1",
    seed: settings.seed,
    time: settings.time,
    traffic: settings.traffic,
    limits: settings.limits,
    targets: settings.targets,
    events: [],
    given: { ...board, parts: [], connections: [], zones: [] },
    stars: { third: { metric: "p99", class: null, min: null, max: 0 } },
    reference: { board: "reference.json" },
    naive: { board: "naive.json" },
    alternatives: [],
    lab: null,
    estimate: null,
    orderPuzzle: null,
    choose: null,
    survive: null,
  };
}

/** Field names as the settings panel shows them, never schema keys. */
const fieldNames: Record<string, string> = {
  seed: "Seed",
  ticks: "Test length",
  tickSeconds: "Step size",
  base: "Requests per second",
  reqBytes: "Request size",
  respBytes: "Response size",
  readRatio: "Read ratio",
  priority: "Priority",
  spikeAt: "Curve start",
  factor: "Curve factor",
  duration: "Curve duration",
  points: "Traffic points",
  budgetUsdPerMonth: "Monthly budget",
  maxParts: "Maximum parts",
  maxEdits: "Maximum edits",
  regions: "Allowed regions",
  targets: "Targets",
  inputTokens: "Input tokens",
  outputTokens: "Output tokens",
};
export function fieldName(keys: readonly string[]) {
  for (const key of [...keys].reverse()) {
    const name = fieldNames[key];
    if (name) return name;
  }
  return "Test settings";
}

// Validate saved and imported data before it reaches the worker. Semantic checks
// also cover constraints that the shared JSON schema cannot express.
export function parseSettings(
  value: unknown,
  model: BoardModel,
  checkBoard = true,
): SandboxSettings {
  if (!value || typeof value !== "object" || !("version" in value) || value.version !== 1)
    throw new Error("These test settings need a newer app. Reset them or reload the app.");
  const settings = value as SandboxSettings;
  const board = simulationSnapshot(model.doc);
  const parsed = safeParse(LevelSpecSchema, sandboxLevel(settings, board));
  if (!parsed.success) {
    const keys = parsed.issues[0]?.path?.map((item) => String(item.key)) ?? [];
    throw new Error(`${fieldName(keys)}: check the value and try again.`);
  }
  const level = parsed.output as LevelSpec;
  const fail = (condition: boolean, message: string) => {
    if (condition) throw new Error(message);
  };
  const classes = level.traffic.classes;
  fail(
    !classes.length || new Set(classes.map((item) => item.id)).size !== classes.length,
    "Use at least one traffic class, with a different name for each class.",
  );
  fail(
    !classes.some((item) => item.id === level.traffic.primaryClass),
    "Select a primary traffic class.",
  );
  for (const item of classes) {
    fail(
      item.destinations.length > 500 ||
        new Set(item.destinations).size !== item.destinations.length ||
        item.destinations.includes(item.from) ||
        (checkBoard && item.destinations.some((id) => !board.parts.some((part) => part.id === id))),
      "Select each required destination once. A destination must be a different part from the source client.",
    );
    fail(
      !/^[a-z0-9]+(?:-[a-z0-9]+)*$/.test(item.id),
      "Use lowercase letters, numbers, and single hyphens for traffic names.",
    );
    fail(
      checkBoard &&
        !board.parts.some(
          (part) => part.id === item.from && model.catalog.get(part.type)?.behaviour === "client",
        ),
      `Select a client part for ${item.id}. Add a client to the board if the list is empty.`,
    );
    fail(
      item.rate.base < 0 || item.readRatio < 0 || item.readRatio > 1,
      "Traffic rate must be zero or more. Read ratio must be between 0 and 1.",
    );
    fail(
      item.reqBytes > 1e12 || item.respBytes > 1e12,
      "Request and response sizes must not exceed 1,000,000,000,000 bytes.",
    );
    const rate = item.rate;
    fail(
      (rate.factor !== null && rate.factor < 0) ||
        (rate.spikeAt !== null && rate.spikeAt < 0) ||
        (rate.duration !== null && rate.duration <= 0),
      "Use a positive curve duration and a nonnegative start time and factor.",
    );
    fail(
      rate.curve === "spike" && [rate.factor, rate.spikeAt, rate.duration].some((v) => v === null),
      "A spike needs a start time, duration, and factor.",
    );
    fail(rate.curve === "points" && !rate.points.length, "Add at least one traffic point.");
    fail(
      rate.points.some(
        (p, i) => p.rate < 0 || p.at < 0 || (i > 0 && p.at <= (rate.points[i - 1]?.at ?? 0)),
      ),
      "Traffic points need nonnegative rates and times in increasing order.",
    );
    if (item.keys)
      fail(
        item.keys.count < 1 ||
          item.keys.zipf < 0 ||
          item.keys.zipf > 4 ||
          item.keys.variantsPerKey < 1 ||
          item.keys.variantsPerKey > item.keys.count ||
          item.keys.missingRatio < 0 ||
          item.keys.missingRatio > 1,
        "Check the key count, variants, and ratios.",
      );
    if (item.retention)
      fail(
        item.retention.aggregateSeconds > item.retention.rawSeconds ||
          item.retention.rawSeconds > item.retention.totalSeconds,
        "Retention must keep total time at least as long as raw time, and raw time at least as long as the aggregation interval.",
      );
  }
  fail(
    level.limits.budgetUsdPerMonth !== null && level.limits.budgetUsdPerMonth < 0,
    "Budget must be zero or more, or blank for no limit.",
  );
  const { allowedParts, bannedParts, hosts } = level.limits;
  fail(
    [...allowedParts, ...bannedParts].some((id) => !model.catalog.has(id)),
    "Select part types from the catalog.",
  );
  fail(
    allowedParts.some((id) => bannedParts.includes(id)),
    "A part type cannot be allowed and banned.",
  );
  if (hosts) {
    fail(
      new Set(hosts.fixed.map((host) => host.id)).size !== hosts.fixed.length,
      "Select each fixed host once.",
    );
    fail(
      hosts.fixed.some(
        (host) =>
          (checkBoard &&
            !board.zones.some((zone) => zone.id === host.id && zone.type === "zone.host")) ||
          [host.vcpu, host.ramGb, host.diskGb, host.nicMbps].some((n) => n <= 0),
      ),
      "Each fixed host needs a host on the board and positive capacity limits.",
    );
  }
  for (const target of level.targets)
    fail(
      (target.min === null) === (target.max === null) ||
        (target.min ?? target.max ?? -1) < 0 ||
        (target.class !== null &&
          target.class !== "*" &&
          !classes.some((item) => item.id === target.class)),
      "Each target needs one nonnegative bound and a valid traffic class.",
    );
  return {
    version: 1,
    seed: level.seed,
    time: level.time,
    traffic: level.traffic,
    limits: level.limits,
    targets: level.targets,
  };
}

export function savedSettings(model: BoardModel): SandboxSettings {
  const value = roots(model.doc).meta.get("sandbox");
  return value === undefined ? defaultSettings(model) : parseSettings(value, model, false);
}
