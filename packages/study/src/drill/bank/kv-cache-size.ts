import { type Draw, type Drill, given } from "../drill.ts";
import { amount, bytes, num } from "../number.ts";
import { type Random, seeded } from "../random.ts";

const anchor =
  "Work out the bytes of one token first. A model with 80 layers and 8 key-value heads of width 128 needs about 330 KB per token in 16-bit.";

function heads(random: Random, context: number, precision: number): Draw {
  const { layers, all } = random.pick([
    { layers: 32, all: 32 },
    { layers: 48, all: 48 },
    { layers: 80, all: 64 },
  ]);
  const variant = random.pick(["multi-head", "grouped-query", "multi-query"] as const);
  const kept = { "multi-head": all, "grouped-query": 8, "multi-query": 1 }[variant];
  const width = 128;
  const token = 2 * layers * kept * width * precision;
  const answer = (token * context) / 1e9;
  return {
    prompt: `A model uses ${variant} attention. How large is the KV cache of one sequence?`,
    given: [
      given("Layers", layers),
      given("Key and value heads", kept),
      given("Head width", width),
      given("Sequence", context, "tokens"),
      given("Bytes per value", precision),
    ],
    answer,
    unit: "GB",
    tolerance: 0.05,
    steps: [
      `One token: 2 (key and value) × ${layers} × ${kept} × ${width} × ${precision} = ${bytes(token)}.`,
      `Sequence: ${bytes(token)} × ${num(context)} tokens = ${amount(answer, "GB")}.`,
    ],
    anchor,
  };
}

function latent(random: Random, context: number, precision: number): Draw {
  const layers = random.pick([48, 61, 80]);
  const compressed = random.pick([384, 512]);
  const rotary = 64;
  const token = layers * (compressed + rotary) * precision;
  const answer = (token * context) / 1e9;
  return {
    prompt:
      "A model uses latent attention. Each layer stores one compressed vector that serves keys and values, plus one shared rotary key. How large is the KV cache of one sequence?",
    given: [
      given("Layers", layers),
      given("Latent width", compressed),
      given("Rotary key width", rotary),
      given("Sequence", context, "tokens"),
      given("Bytes per value", precision),
    ],
    answer,
    unit: "GB",
    tolerance: 0.05,
    steps: [
      `One token: ${layers} × (${compressed} + ${rotary}) × ${precision} = ${bytes(token)}. No factor 2, because one latent serves keys and values.`,
      `Sequence: ${bytes(token)} × ${num(context)} tokens = ${amount(answer, "GB")}.`,
    ],
    anchor,
  };
}

export const kvCacheSize: Drill = {
  id: "kv-cache-size",
  title: "KV cache of one sequence",
  track: "inference",
  lessons: ["kv-cache-memory", "multi-head-variants", "latent-attention"],
  generate(seed) {
    const random = seeded(seed);
    const context = random.pick([4096, 8192, 16_384, 32_768, 131_072]);
    const precision = random.pick([1, 2]);
    return random.next() < 0.25
      ? latent(random, context, precision)
      : heads(random, context, precision);
  },
};
