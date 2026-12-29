import type { LevelSpec } from "@cogore/schema";
import { describe, expect, it } from "vitest";
import { readQueueView } from "./queue-view";
import { queueViewV1, queueViewV2 } from "./queue-view.fixture";

const level = (schema: number) => ({ lab: { kind: "workQueue", source: { schema } } }) as LevelSpec;

describe("checked queue display replies", () => {
  it("accepts each exact generated view only for its loaded source", () => {
    for (const [schema, view] of [
      [1, queueViewV1()],
      [2, queueViewV2()],
    ] as const) {
      expect(readQueueView(JSON.stringify(view), level(schema))).toEqual(view);
      expect(() => readQueueView(JSON.stringify(view), level(schema === 1 ? 2 : 1))).toThrow(
        "model",
      );
    }
  });
  it("rejects an unsupported or missing source without trying a fallback", () => {
    for (const input of [level(0), level(3), {} as LevelSpec])
      expect(() => readQueueView(JSON.stringify(queueViewV2()), input)).toThrow();
  });
  it("checks every nested receipt, closure, command and witness through the generated contract", () => {
    for (const change of [
      (view: any) => {
        view.result.nodes[2].retained[0].reason = "complete";
      },
      (view: any) => {
        delete view.result.nodes[2].retained[0].receipt.authorityId;
      },
      (view: any) => {
        view.result.nodes[2].retained[0].receipt.deadlineMs = 1.5;
      },
      (view: any) => {
        view.result.trace[0].command = "invented";
      },
      (view: any) => {
        view.result.trace[0].witnesses = ["wrongWorker"];
      },
      (view: any) => {
        view.result.trace[0].after.debug = true;
      },
      (view: any) => {
        view.result.pass = true;
      },
      (view: any) => {
        view.result.cursor = 8193;
      },
    ]) {
      const view = queueViewV2();
      change(view);
      expect(() => readQueueView(JSON.stringify(view), level(2))).toThrow();
    }
  });
  it("rejects output over the byte limit before parsing or building display state", () => {
    expect(() => readQueueView(" ".repeat(32 * 1024 * 1024 + 1), level(2))).toThrow("Invalid");
    expect(() => readQueueView("é".repeat(16 * 1024 * 1024 + 1), level(2))).toThrow("Invalid");
  });
});
