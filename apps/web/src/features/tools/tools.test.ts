import { describe, expect, it } from "vitest";
import { cleanValues, startValues, type Tool } from "./tool";
import { tools } from "./tools";

const tool = (id: string): Tool => {
  const found = tools.find((item) => item.id === id);
  if (!found) throw new Error(`Unknown tool: ${id}`);
  return found;
};
const rows = (id: string, values: Record<string, number> = {}) => {
  const item = tool(id);
  const { rows: list } = item.calculate({ ...startValues(item), ...values });
  return Object.fromEntries(list.map(({ label, value }) => [label, value]));
};

describe("calculators", () => {
  it("gives a finite answer for the start values, each example and each limit", () => {
    for (const item of tools) {
      const start = startValues(item);
      const limits = item.fields.flatMap(({ id, min, max, choices }) =>
        (choices ? choices.map(({ value }) => value) : [min, max]).map((value) => ({
          [id]: value,
        })),
      );
      for (const values of [{}, ...item.examples.map((example) => example.values), ...limits]) {
        const { rows: list, steps } = item.calculate({ ...start, ...values });
        for (const text of [...list.map(({ value }) => value), ...steps])
          expect(text, `${item.id} ${JSON.stringify(values)}`).not.toMatch(
            /NaN|Infinity|∞|undefined/,
          );
      }
    }
  });
  it("names only its own fields in the examples", () => {
    for (const item of tools)
      for (const { values } of item.examples)
        expect(Object.keys(startValues(item))).toEqual(expect.arrayContaining(Object.keys(values)));
  });
  it("keeps each input inside its limits", () => {
    const item = tool("kv-cache-calculator");
    expect(cleanValues(item, { layers: -5, bits: 7, heads: Number.NaN })).toMatchObject({
      layers: 1,
      bits: 16,
      heads: 8,
    });
  });
  // The numbers in the texts and the questions of each page.
  it("agrees with the numbers in the text", () => {
    expect(rows("kv-cache-calculator")).toMatchObject({
      "One token": "328 KB",
      "One sequence": "2.68 GB",
    });
    expect(rows("llm-vram-calculator", { weightBits: 16 }).Weights).toBe("140 GB");
    expect(rows("llm-vram-calculator").Weights).toBe("37.2 GB");
    expect(rows("llm-vram-calculator", { parameters: 8 }).Weights).toBe("4.25 GB");
    expect(rows("llm-parameter-calculator")).toMatchObject({
      Parameters: "8.03 billion",
      "Training FLOPs for one token": "61.1 billion",
    });
    expect(rows("llm-training-cost-calculator")).toMatchObject({
      "Time on the clock": "49.4 days",
      "GPU hours": "4.86 million",
    });
    expect(rows("training-memory-calculator")).toMatchObject({
      "State on each GPU": "14 GB",
      "No sharding": "112 GB",
    });
    expect(rows("checkpoint-interval-calculator")).toMatchObject({
      "Time between saves": "96.8 min",
      "Time between failures of the cluster": "39.1 h",
    });
    expect(
      rows("requests-per-second-calculator", { users: 1_000_000, reads: 1, writes: 0 }),
    ).toMatchObject({ "Average requests per second": "11.6", "Peak requests per second": "34.7" });
  });
});
