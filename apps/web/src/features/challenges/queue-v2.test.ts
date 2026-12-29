import { createDocument, simulationSnapshot } from "@cogore/board";
import { type Messages, message } from "@cogore/i18n";
import type {
  BoardSnapshot,
  BuiltChallenge,
  LevelSpec,
  PartSpec,
  PriceTable,
  SimOutputSummary,
  TestReport,
} from "@cogore/schema";
import { createElement } from "react";
import { renderToStaticMarkup } from "react-dom/server";
import { describe, expect, it, vi } from "vitest";
import fixture from "../../../../../packages/board/src/model/queue-v2.fixture.json";
import en from "../../../../../packages/i18n/messages/en.json";
import { queueViewV1, queueViewV2 } from "../../../../../packages/sim/src/queue-view.fixture";
import { createChallengeBoardLabels } from "./board-labels";
import { beginBurnIn, finishBurnIn, newProgress, passStage } from "./progress";
import { QueueStateV2 } from "./QueueStateV2";
import { loadChallengeStage } from "./queue-load";
import { queueModelMatches, queuePassed } from "./queue-result";
import { type RestoreSimulator, recheckProgress } from "./restore";

const spec = fixture.challenge as unknown as BuiltChallenge["spec"];
const built: BuiltChallenge = {
  spec,
  stages: Object.fromEntries(
    spec.stages.map((stage) => [
      stage.id,
      {
        spec: stage.level,
        par: { costUsdMonth: 32, p99Ms: 0, parts: 3 },
        boards: {},
      },
    ]),
  ),
};
const identity = {
  challengeId: spec.id,
  contentVersion: "queue-v2-test",
  simVersion: spec.stages[0]!.level.simVersion,
};
function report(): TestReport {
  return {
    simVersion: identity.simVersion,
    pass: true,
    targets: [],
    limits: [],
    costUsdMonth: 32,
    invoice: [],
    p50Ms: 0,
    p99Ms: 0,
    parts: 3,
    availability: 1,
    correctness: {
      lostWrites: 0,
      staleReads: 0,
      readYourWritesViolations: 0,
      duplicates: 0,
      doubleSpends: 0,
      doubleBookings: 0,
      outOfOrder: 0,
      lateEventsDropped: 0,
      splitBrainWrites: 0,
    },
    classes: [],
    edits: null,
    stars: 3,
    compositeScore: 100,
    bottleneck: null,
    ticksCompleted: 1,
  };
}
const t = (key: keyof Messages) => message(key, en);

describe("V2 challenge display and carry", () => {
  it("uses the model discriminator for pass values without treating a V1 pass as V2", () => {
    const one = queueViewV1(),
      two = queueViewV2();
    one.result.pass = true;
    two.result.passed = true;
    expect(queuePassed(one)).toBe(true);
    expect(queuePassed(two)).toBe(true);
    const level = spec.stages[0]!.level;
    expect(queueModelMatches(two, level)).toBe(true);
    expect(queueModelMatches(one, level)).toBe(false);
    expect(queueModelMatches(two, { ...level, lab: null })).toBe(false);
  });
  it("shows full receipt authority, issuer, attempt, generation, deadline and closure reason", () => {
    const view = queueViewV2();
    const html = renderToStaticMarkup(
      createElement(QueueStateV2, {
        result: view.result,
        jobs: ["poison"],
        t,
        onScrub: () => {},
        busy: false,
      }),
    );
    for (const field of [
      "worker",
      "issuer",
      "authority",
      "attempts",
      "generation",
      "deadline",
      "reason",
      "due",
      "before",
      "after",
    ])
      if (field !== "before")
        expect(html).toContain(t(`challenge.workQueueV2.field.${field}` as keyof Messages));
    expect(html).toContain("140 ms");
    expect(html).toContain("150 ms");
    expect(html).toContain(t("challenge.workQueueV2.closeReason.failed"));
    expect(html).toContain(t("challenge.workQueueV2.closeReason.expired"));
    expect(html).not.toContain("&quot;receipt&quot;");
  });
  it("limits mounted receipt and event rows while keeping navigation to the final page", () => {
    const view = queueViewV2();
    const event = view.result.trace[0]!;
    view.result.trace = Array.from({ length: 8192 }, (_, index) => ({ ...event, sequence: index }));
    view.result.cursor = 8192;
    const html = renderToStaticMarkup(
      createElement(QueueStateV2, {
        result: view.result,
        jobs: ["poison"],
        t,
        onScrub: () => {},
        busy: true,
      }),
    );
    expect(html.match(/data-event-cursor=/g)).toHaveLength(64);
    expect(html).toContain("8129 - 8192");
    expect(html.match(/<button[^>]*disabled/g)).toHaveLength(64);
  });
  it("gives V2 only four numeric labels and exact typed port descriptions", () => {
    const presentation = createChallengeBoardLabels(en as Messages, "en", spec.stages[0]!.level);
    expect(
      Object.values(presentation.propertyLabels)
        .flatMap((fields) => Object.keys(fields))
        .sort(),
    ).toEqual(["capacityJobs", "maxAttempts", "retryDelayMs", "visibilityTimeoutMs"]);
    expect(presentation.portLabels?.description("queue.inbox", "reserve")).toBe(
      t("challenge.workQueueV2.portDescription.inbox.reserve"),
    );
    expect(presentation.labels.partTitle("queue.worker", "wqWorker0000")).toBe(
      `${t("challenge.workQueueV2.role.worker")} 1`,
    );
    const v1 = createChallengeBoardLabels(en as Messages, "en");
    expect(v1.portLabels).toBeUndefined();
    expect(Object.keys(v1.propertyLabels["queue.work"]!)).toHaveLength(8);
  });
  it("carries the complete accepted topology and allowed settings, then freezes that exact final board", () => {
    let progress = newProgress(identity);
    for (const [index, stage] of spec.stages.entries()) {
      const draft = createDocument(
        structuredClone(
          index % 2 ? fixture.alternative : fixture.reference,
        ) as unknown as BoardSnapshot,
      );
      const board = simulationSnapshot(draft);
      draft.destroy();
      board.parts.find((part) => part.type === "queue.inbox")!.props.capacityJobs = 7;
      const passed = {
        stageId: stage.id,
        hintTier: 0,
        board,
        report: report(),
        inputHash: "a".repeat(64),
      };
      progress = passStage(progress, built, passed);
      const accepted = structuredClone(board);
      board.connections = [];
      expect(progress.stages[index]!.board).toEqual(accepted);
    }
    const final = beginBurnIn(progress, built);
    expect(final.burnIn?.board).toEqual(progress.stages[5]!.board);
    expect(final.burnIn?.board).not.toBe(progress.stages[5]!.board);
    const complete = finishBurnIn(final, built, report(), "b".repeat(64));
    expect(() => finishBurnIn(complete, built, report(), "c".repeat(64))).toThrow();
    expect(() => passStage(final, built, progress.stages[0]!)).toThrow();
  });
});

describe("V2 trusted catalog loading and restore", () => {
  const catalog = Object.values(fixture.catalog.parts) as unknown as PartSpec[];
  const price = {} as PriceTable;
  it("requires the six trusted roles only for V2 and preserves original definitions", async () => {
    const level = spec.stages[0]!.level,
      api = { load: vi.fn(async () => {}) };
    await loadChallengeStage(api, level, price, [...catalog, { ...catalog[0]!, id: "other" }]);
    expect(api.load).toHaveBeenLastCalledWith(
      level,
      price,
      level.given.catalogVersion,
      fixture.catalog,
    );
    for (const invalid of [undefined, catalog.slice(1), [...catalog, catalog[0]!]])
      await expect(loadChallengeStage(api, level, price, invalid)).rejects.toThrow("unavailable");
    expect(api.load).toHaveBeenCalledOnce();
    const old = {
      ...level,
      lab: { kind: "workQueue", source: { schema: 1 } },
    } as unknown as LevelSpec;
    await loadChallengeStage(api, old, price);
    expect(api.load).toHaveBeenLastCalledWith(old, price, old.given.catalogVersion);
  });
  it("passes the trusted catalog on every stage and final recheck and refuses a missing catalog", async () => {
    let progress = newProgress(identity);
    for (const stage of spec.stages)
      progress = passStage(progress, built, {
        stageId: stage.id,
        hintTier: 0,
        board: fixture.reference as unknown as BoardSnapshot,
        report: report(),
        inputHash: "a".repeat(64),
      });
    progress = finishBurnIn(beginBurnIn(progress, built), built, report(), "a".repeat(64));
    const view = queueViewV2();
    view.result.passed = true;
    view.inputHash = "a".repeat(64);
    const load = vi.fn(async () => {}),
      dispose = vi.fn();
    const simulator = {
      dispose,
      api: {
        load,
        setBoard: async () => ({ valid: true, costUsdMonth: 0, limits: [], issues: [] }),
        run: async () => ({ report: report() }) as SimOutputSummary,
        queueStart: async () => ({ epoch: 1, view }),
        queueFinish: async () => ({ epoch: 1, view }),
      },
    } as RestoreSimulator;
    const prices = Object.fromEntries(spec.stages.map((stage) => [stage.level.priceTable, price]));
    await recheckProgress(progress, built, prices, () => simulator, catalog);
    expect(load).toHaveBeenCalledTimes(7);
    for (const call of load.mock.calls as unknown[][]) expect(call[3]).toEqual(fixture.catalog);
    expect(dispose).toHaveBeenCalledOnce();
    load.mockClear();
    await expect(recheckProgress(progress, built, prices, () => simulator)).rejects.toThrow(
      "unavailable",
    );
    expect(load).not.toHaveBeenCalled();
    expect(dispose).toHaveBeenCalledTimes(2);
  });
});
