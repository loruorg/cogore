import type { LevelSpec } from "@cogore/schema";
import { describe, expect, it } from "vitest";
import level from "../../content/levels/signal/signal-01.json";
import { extBlocks, needsExtModule } from "./ext-blocks";

const plain = level as unknown as LevelSpec;
function withClass(fields: Record<string, unknown>): LevelSpec {
  const [first, ...rest] = plain.traffic.classes;
  return {
    ...plain,
    traffic: { ...plain.traffic, classes: [{ ...first, ...fields }, ...rest] },
  } as LevelSpec;
}

describe("extended module rule", () => {
  it("keeps an ordinary level in the core module", () => {
    expect(extBlocks(plain)).toEqual([]);
    expect(needsExtModule(plain)).toBe(false);
    expect(
      needsExtModule(withClass({ destinations: [], automated: false, labels: null, llm: null })),
    ).toBe(false);
  });

  it("names every extended block in the native order", () => {
    const all = {
      ...withClass({
        llm: {},
        voice: {},
        chain: {},
        e2e: {},
        client: {},
        stream: {},
        monitoring: {},
        automated: true,
        sessions: {},
        table: {},
        topK: {},
        ids: {},
        claims: {},
        labels: {},
        saga: {},
        retention: {},
        destinations: ["a"],
        destination: "a",
      }),
      limits: { ...plain.limits, billedItems: ["llm.tokens"] },
      survive: { waves: [{ events: [{ kind: "corrupt" }] }] },
      isolationRules: [{}],
      replicationTiming: { db: {} },
      regionRtt: [{}],
      events: [{ kind: "config_change" }],
    } as unknown as LevelSpec;
    expect(extBlocks(all)).toEqual([
      "llm",
      "voice",
      "llm.tokens",
      "chain",
      "e2e",
      "client",
      "stream",
      "monitoring",
      "automated",
      "sessions",
      "table",
      "topK",
      "ids",
      "claims",
      "labels",
      "saga",
      "retention",
      "destinations",
      "destination",
      "survive",
      "isolationRules",
      "replicationTiming",
      "regionRtt",
      "deploy",
      "corrupt",
    ]);
  });

  it("finds a change or corruption in authored events only", () => {
    const deploy = { ...plain, events: [{ kind: "deploy" }] } as unknown as LevelSpec;
    const fail = { ...plain, events: [{ kind: "fail" }] } as unknown as LevelSpec;
    expect(extBlocks(deploy)).toEqual(["deploy"]);
    expect(extBlocks(fail)).toEqual([]);
  });
});
