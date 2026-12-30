import { readdirSync, readFileSync } from "node:fs";
import { fileURLToPath } from "node:url";
import { describe, expect, it } from "vitest";
import { computeOptimalSize } from "./bank/compute-optimal-size.ts";
import {
  amount,
  type Draw,
  drills,
  gradeAnswer,
  num,
  readAnswer,
  type Tried,
  weakSpots,
} from "./index.ts";

/** Each answer again, from the given values alone and by another route than the drill file. */
type Read = (label: string) => number;
const share = (value: number) => value / 100;
const again: Record<string, (g: Read, draw: Draw) => number> = {
  "parameter-count": (g) => {
    const block =
      g("Width") *
      (2 * (g("Width") + g("Key and value heads") * g("Head width")) + 3 * g("Feed-forward width"));
    return g("Layers") * block + 2 * g("Width") * g("Vocabulary");
  },
  "flops-per-token": (g) => 6 * (g("Parameters") + 2 * g("Layers") * g("Width") * g("Context")),
  "training-days": (g) =>
    (6 * g("Parameters") * g("Training tokens")) /
    (86_400 * g("GPUs") * g("Peak per GPU") * 1e10 * g("MFU")),
  "kv-cache-size": (g, draw) => {
    const latent = draw.given.some((item) => item.label === "Latent width");
    const values = latent
      ? g("Latent width") + g("Rotary key width")
      : 2 * g("Key and value heads") * g("Head width");
    return (values * g("Layers") * g("Sequence") * g("Bytes per value")) / 1e9;
  },
  "batch-that-fits": (g) =>
    Math.floor(
      (0.9e9 * g("GPUs") * g("Memory per GPU") - 2 * g("Parameters")) /
        (1e3 * g("KV cache per token") * g("Sequence")),
    ),
  "sharding-memory": (g) => {
    const kept = [16, 4, 2, 0][g("ZeRO stage")] ?? Number.NaN;
    return (g("Parameters") * (kept * g("GPUs") + 16 - kept)) / g("GPUs") / 1e9;
  },
  "all-reduce-time": (g) => {
    const hop = g("Buffer") / g("Ranks") / g("Bandwidth") + g("Latency per step") / 1e6;
    return 1000 * 2 * (g("Ranks") - 1) * hop;
  },
  "pipeline-bubble": (g) =>
    100 * (1 - g("Micro-batches per step") / (g("Micro-batches per step") + g("Stages") - 1)),
  "checkpoint-interval": (g) => {
    // The minimum of the loss, by search.
    const loss = (t: number) =>
      g("Time of one save") / t + t / (120 * g("Mean time between failures"));
    let [low, high] = [0.1, 2000];
    for (let i = 0; i < 200; i++) {
      const [a, b] = [low + (high - low) / 3, high - (high - low) / 3];
      if (loss(a) < loss(b)) high = b;
      else low = a;
    }
    return low;
  },
  "run-goodput": (g) =>
    100 -
    (100 * g("Time of one save")) / g("Time between saves") -
    (100 * (g("Time between saves") + 2 * g("Restart"))) / (120 * g("Mean time between failures")),
  "cluster-mtbf": (g) =>
    1 / (g("GPUs") / g("GPUs per node") / g("Mean time between failures of a node")),
  "cluster-power": (g) =>
    (g("PUE") * g("GPUs") * g("Power per GPU") * (100 + g("Rest of the server"))) / 1e8,
  "run-cost": (g) =>
    (2400 * g("GPUs") * g("Days of progress") * g("Price of a GPU hour")) / g("Goodput"),
  "tokens-per-gpu-second": (g) => (g("Peak per GPU") * 1e10 * g("MFU")) / g("Parameters") / 6,
  "decode-limit": (g) =>
    (8e10 * g("GPUs") * g("Memory bandwidth per GPU") * g("Bandwidth you reach")) /
    (g("Parameters") * g("Bits per weight")),
  "prefill-time": (g) =>
    (2000 * g("Parameters") * g("Prompt")) /
    (g("GPUs") * g("Peak per GPU") * 1e10 * g("Share of peak")),
  "cost-per-token": (g) =>
    (g("GPUs") * g("Price of a GPU hour")) /
    ((g("Speed of the replica") * share(g("Utilization")) * 3600) / 1e6),
  "speculative-speedup": (g) => {
    let tokens = 0;
    for (let i = 0; i <= g("Draft tokens per round"); i++)
      tokens += g("Acceptance probability") ** i;
    return tokens / (1 + g("Draft tokens per round") * g("Cost of a draft token, in large passes"));
  },
  "compute-optimal-size": (g) => (g("Compute") / 6 / g("Tokens per parameter")) ** 0.5,
  "epochs-per-source": (g) =>
    (g("Training tokens") / g("Tokens in the source")) * share(g("Share of the mixture")),
  "band-match-probability": (g) => {
    let none = 1;
    for (let i = 0; i < g("Bands"); i++) none *= 1 - g("Similarity") ** g("Rows per band");
    return 100 - 100 * none;
  },
  perplexity: (g) => Math.E ** g("Loss"),
  "bits-per-byte": (g) => (g("Loss") * Math.LOG2E) / g("Bytes per token"),
  "starting-loss": (g) => Math.log2(g("Vocabulary")) * Math.LN2,
  "gradient-noise-scale": (g) =>
    g("Distance of one sequence") ** 2 / g("Norm of the true gradient") ** 2,
  "score-interval": (g) => 1.96 * Math.sqrt((g("Score") * (100 - g("Score"))) / g("Questions")),
  "questions-for-a-gap": (g) => (16 * g("Score near") * (100 - g("Score near"))) / g("Gap") ** 2,
  "advantage-by-hand": (g) => {
    let [advantage, next] = [0, 0];
    for (const step of [3, 2, 1]) {
      const error = g(`Reward ${step}`) + g("Discount") * next - g(`Value ${step}`);
      advantage = error + g("Discount") * g("Lambda") * advantage;
      next = g(`Value ${step}`);
    }
    return advantage;
  },
  "clipped-objective": (g) => {
    const ratio = Math.exp(g("Log probability now") - g("Log probability before"));
    const advantage = g("Advantage");
    const clip = g("Clip range");
    // Good moves are capped, bad moves are not.
    return advantage > 0
      ? advantage * Math.min(ratio, 1 + clip)
      : advantage * Math.max(ratio, 1 - clip);
  },
  "group-advantage": (g) => {
    const passes = g("Samples that passed");
    const fails = g("Samples") - passes;
    return g("Reward of this sample") ? Math.sqrt(fails / passes) : -Math.sqrt(passes / fails);
  },
  "rollout-workers": (g) =>
    Math.ceil(
      (g("Samples per training step") * g("Mean length of a sample")) /
        (g("Time of a training step") * g("Speed of one worker")),
    ),
  "quantized-size": (g) =>
    (g("Parameters") * g("Bits per weight") +
      (g("Parameters") / g("Weights per group")) * g("Bits per scale")) /
    8e9,
  "storage-read-rate": (g) =>
    (g("GPUs") * g("Speed per GPU") * g("Bytes per token") * g("Bytes read per byte used")) / 1e6,
  "false-positive-reward": (g) => {
    const right = share(g("Samples that are right"));
    return (
      right -
      right * share(g("Right samples it rejects")) +
      (1 - right) * share(g("Wrong samples it accepts"))
    );
  },
};

/** The span of answers that a real system can have. */
const sensible: Record<string, [number, number]> = {
  "parameter-count": [1e9, 1e11],
  "flops-per-token": [1e10, 2e12],
  "training-days": [2, 200],
  "kv-cache-size": [0.01, 400],
  "batch-that-fits": [4, 2000],
  "sharding-memory": [0.3, 250],
  "all-reduce-time": [1, 2000],
  "pipeline-bubble": [1, 95],
  "checkpoint-interval": [5, 200],
  "run-goodput": [55, 99],
  "cluster-mtbf": [1, 400],
  "cluster-power": [0.5, 300],
  "run-cost": [5e4, 3e8],
  "tokens-per-gpu-second": [100, 5e5],
  "decode-limit": [2, 20_000],
  "prefill-time": [0.5, 100_000],
  "cost-per-token": [0.1, 20],
  "speculative-speedup": [0.7, 6],
  "compute-optimal-size": [1e9, 1e12],
  "epochs-per-source": [0.05, 100],
  "band-match-probability": [3, 99.5],
  perplexity: [3, 110],
  "bits-per-byte": [0.3, 2],
  "starting-loss": [5, 13],
  "gradient-noise-scale": [10, 50_000],
  "score-interval": [0.5, 11],
  "questions-for-a-gap": [20, 50_000],
  "advantage-by-hand": [0.3, 4],
  "clipped-objective": [0.3, 3.5],
  "group-advantage": [0.2, 4],
  "rollout-workers": [5, 1000],
  "quantized-size": [1, 500],
  "storage-read-rate": [1, 3000],
  "false-positive-reward": [0.01, 1],
};
const seeds = Array.from({ length: 200 }, (_, seed) => seed);

describe("the drill bank", () => {
  it("uses the same compute budget as the published daily estimate", () => {
    const draw = computeOptimalSize.generate(7);
    expect(draw.given[0]?.value).toBe(1e23);
    expect(draw.answer).toBe(Math.sqrt(1e23 / (6 * 200)));
  });
  it("lists each file once, under its own ID", () => {
    const files = readdirSync(fileURLToPath(new URL("./bank", import.meta.url))).map((name) =>
      name.replace(".ts", ""),
    );
    expect(drills.map((drill) => drill.id).sort()).toEqual(files.sort());
  });
  it("names real tracks", () => {
    const text = readFileSync(
      new URL("../../../content/study/tracks.yaml", import.meta.url),
      "utf8",
    );
    for (const drill of drills) expect(text, drill.id).toContain(`id: ${drill.track},`);
  });
  it("keeps head counts, read factors and perplexity units consistent across the bank", () => {
    const factors = new Set<number>();
    for (const drill of drills) {
      for (let seed = 0; seed < 512; seed++) {
        const draw = drill.generate(seed);
        const label = `${drill.id} seed ${seed}`;
        const values = new Map(draw.given.map(({ label, value }) => [label, value]));
        const kv = values.get("Key and value heads");
        const width = values.get("Width");
        if (kv !== undefined && width !== undefined) {
          const headWidth = values.get("Head width") ?? Number.NaN;
          expect(Number.isInteger(width / headWidth / kv), label).toBe(true);
        }
        const factor = values.get("Bytes read per byte used");
        if (factor !== undefined) {
          factors.add(factor);
          expect(factor, label).toBeGreaterThanOrEqual(1);
          expect(draw.prompt, label).toContain(
            factor === 1 ? "exactly the bytes it uses" : "more than the batch uses",
          );
        }
        if (drill.id === "perplexity") {
          expect(draw.unit, label).toBe("");
          expect(draw.steps.join(" "), label).not.toMatch(/\d\s+tokens?\b/u);
        }
      }
    }
    expect(factors.has(1)).toBe(true);
    expect(factors.size).toBeGreaterThan(1);
  }, 30_000);
  it.each(drills.map((drill) => [drill.id, drill] as const))(
    "%s holds for 200 seeds",
    (id, drill) => {
      const seen = new Set<string>();
      const formula = again[id];
      const [min, max] = sensible[id] ?? [Number.NaN, Number.NaN];
      if (!formula) throw new Error(`No second formula for ${id}`);
      for (const seed of seeds) {
        const draw = drill.generate(seed);
        expect(drill.generate(seed)).toEqual(draw);
        seen.add(JSON.stringify(draw.given));
        const read = (label: string) => {
          const item = draw.given.find((entry) => entry.label === label);
          if (!item) throw new Error(`${id} has no ${label}`);
          return item.value;
        };
        const size = Math.abs(draw.answer);
        expect(Math.abs(formula(read, draw) - draw.answer) / size).toBeLessThan(1e-6);
        expect(size, `${id} ${seed}`).toBeGreaterThanOrEqual(min);
        expect(size, `${id} ${seed}`).toBeLessThanOrEqual(max);
        expect(draw.tolerance).toBeGreaterThan(0);
        expect(draw.tolerance).toBeLessThanOrEqual(0.1);
        expect(draw.steps.at(-1), `${id} ${seed}`).toContain(num(draw.answer));
        const text = [draw.prompt, draw.anchor, ...draw.steps].join(" ");
        expect(text, `${id} ${seed}`).not.toMatch(
          /NaN|undefined|Infinity|\d\.\d{6,}|[;\u2013\u2014]/u,
        );
        // What the page shows as the answer is an answer the page accepts.
        const typed = readAnswer(String(Number(draw.answer.toPrecision(3))), draw.unit);
        expect(gradeAnswer(typed ?? Number.NaN, draw)).toBe("right");
      }
      // Eleven vocabularies and 33 losses are few, but no drill may be a single question.
      expect(seen.size).toBeGreaterThanOrEqual(10);
    },
  );
});

describe("reading an answer", () => {
  it.each([
    ["1.2e9", "parameters", 1.2e9],
    ["1.2B", "parameters", 1.2e9],
    ["7B parameters", "parameters", 7e9],
    ["98304 B", "bytes", 98304],
    ["96 KiB", "bytes", 98304],
    ["98,304 bytes", "bytes", 98304],
    ["98304 bytes", "KiB", 96],
    ["1.2 billion", "parameters", 1.2e9],
    ["70b parameters", "parameters", 7e10],
    ["1.2 GB", "GB", 1.2],
    ["1200 MB", "GB", 1.2],
    ["500M", "GB", 0.5],
    ["1.2 TB", "GB", 1200],
    ["1 GiB", "GB", 1.073741824],
    ["40 mb/s", "MB/s", 40],
    ["3/4", "", 0.75],
    ["1/8 GB", "GB", 0.125],
    ["25%", "", 0.25],
    ["12%", "%", 12],
    ["12", "%", 12],
    ["1,200", "tokens", 1200],
    ["1 200 000", "tokens", 1.2e6],
    ["1,5", "GB", 1.5],
    ["2 h", "min", 120],
    ["2 weeks", "days", 14],
    ["0.5 s", "ms", 500],
    ["3.8 x 10^12", "FLOP", 3.8e12],
    ["10^12", "FLOP", 1e12],
    ["2 TFLOP", "FLOP", 2e12],
    ["$1.5M", "USD", 1.5e6],
    ["2k", "tokens/s", 2000],
    ["-0.4", "", -0.4],
    [".5", "", 0.5],
    ["15 MW", "MW", 15],
    ["15000 kW", "MW", 15],
  ])("%s in %s", (typed, unit, value) => {
    expect(readAnswer(typed, unit)).toBeCloseTo(value, 9);
  });
  it.each(["", "abc", "12 apples", "1/0", "3 GB"])("refuses %s as tokens", (typed) => {
    expect(readAnswer(typed, "tokens")).toBeUndefined();
  });
  it("grades by the power of ten", () => {
    const draw = { answer: 100, tolerance: 0.1 };
    expect(gradeAnswer(110, draw)).toBe("right");
    expect(gradeAnswer(200, draw)).toBe("close");
    expect(gradeAnswer(1000, draw)).toBe("wrong");
    expect(gradeAnswer(-100, draw)).toBe("wrong");
  });
});

it("writes numbers for reading", () => {
  expect(num(4096)).toBe("4,096");
  expect(num(70_553_600_000)).toBe("70.6 billion");
  expect(num(999_999_999)).toBe("1 billion");
  expect(num(3.8e25)).toBe("3.8 × 10²⁵");
  expect(num(0.0004)).toBe("4 × 10⁻⁴");
  expect(amount(12.345, "%")).toBe("12.3%");
});

describe("weak spots", () => {
  const tried = (drill: string, correct: boolean, day: number): Tried => ({
    drill,
    correct,
    at: new Date(Date.UTC(2026, 0, day)).toISOString(),
  });
  it("puts misses first, then drills never tried, then solid ones", () => {
    const order = weakSpots(
      ["solid", "new", "missed"],
      [tried("solid", true, 1), tried("solid", true, 2), tried("missed", false, 1)],
    );
    expect(order).toEqual(["missed", "new", "solid"]);
  });
  it("counts the newest answers most", () => {
    const order = weakSpots(
      ["better", "worse"],
      [
        tried("better", true, 3),
        tried("worse", true, 1),
        tried("better", false, 1),
        tried("worse", false, 3),
      ],
    );
    expect(order).toEqual(["worse", "better"]);
  });
});
