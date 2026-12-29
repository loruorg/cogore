import {
  type BoardSnapshot,
  type BuiltChallenge,
  type BuiltLevel,
  type PartSpec,
  type PriceTable,
  type TestReport,
  TestReportSchema,
} from "@cogore/schema";
import { createSimulator } from "@cogore/sim";
import type { SimWorker } from "@cogore/sim/api";
import * as v from "valibot";
import { type ChallengeProgress, validateProgress } from "./progress";
import { loadChallengeStage } from "./queue-load";
import { queueModelMatches, queuePassed } from "./queue-result";
import { burnInLevel, hashHex, isQueueLevel, runOptions } from "./stage-flow";

export interface RestoreSimulator {
  api: Pick<SimWorker, "load" | "setBoard" | "run" | "queueStart" | "queueFinish">;
  dispose(): void;
}

function reportBytes(report: TestReport): string {
  try {
    return JSON.stringify(v.parse(TestReportSchema, report), (_key, value: unknown) =>
      value !== null && typeof value === "object" && !Array.isArray(value)
        ? Object.fromEntries(Object.entries(value).sort(([a], [b]) => a.localeCompare(b)))
        : value,
    );
  } catch (cause) {
    throw new Error("challenge.invalidProgress", { cause });
  }
}

/** A Path stage runs without par: its checked Path pack has its own (as in StageFlow). */
function stageOptions(built: BuiltLevel, hintTier: number) {
  return built.spec.lab?.kind === "path"
    ? { hintTier, timeline: true, visual: false }
    : runOptions(built, hintTier);
}

/** The one recheck that runs on this page, if any. */
let running: { key: string; factory: () => RestoreSimulator; promise: Promise<void> } | undefined;

/** Call after local validation, before saved stars or Continue become available.
 * No worker is created at module load or for an empty attempt.
 *
 * Single flight: a second call for the same saved attempt (a restore that runs again) shares
 * the running check, and any other call waits until it ends. So a page never runs two
 * simulator workers that check the same saved stages and load the same Path packs at once.
 */
export function recheckProgress(
  progress: ChallengeProgress,
  challenge: BuiltChallenge,
  prices: Record<string, PriceTable>,
  factory: () => RestoreSimulator = createSimulator,
  catalog?: PartSpec[],
): Promise<void> {
  const key = JSON.stringify([challenge.spec.id, progress]);
  if (running && running.key === key && running.factory === factory) return running.promise;
  const previous = running?.promise.catch(() => undefined);
  const promise = (async () => {
    await previous;
    await checkOnce(progress, challenge, prices, factory, catalog);
  })();
  const entry = { key, factory, promise };
  running = entry;
  const settle = () => {
    if (running === entry) running = undefined;
  };
  promise.then(settle, settle);
  return promise;
}

async function checkOnce(
  progress: ChallengeProgress,
  challenge: BuiltChallenge,
  prices: Record<string, PriceTable>,
  factory: () => RestoreSimulator,
  catalog?: PartSpec[],
): Promise<void> {
  let simulator: RestoreSimulator | undefined;
  const invalid = () => new Error("challenge.invalidProgress");
  try {
    const checked = validateProgress(progress, progress, challenge);
    if (checked.stages.length === 0) return;
    simulator = factory();
    const api = simulator.api;
    const verify = async (
      built: BuiltLevel,
      board: BoardSnapshot,
      report: TestReport,
      inputHash: string,
      hintTier: number,
    ) => {
      const price = prices[built.spec.priceTable];
      if (!price) throw new Error("challenge.unavailable");
      // Queue levels pin the engine version. A normal level names its content rules
      // version; the report version is checked against the attempt above.
      if (isQueueLevel(built.spec) && built.spec.simVersion !== checked.simVersion) throw invalid();
      await loadChallengeStage(api, built.spec, price, catalog);
      if (!(await api.setBoard(board)).valid) throw invalid();
      const options = stageOptions(built, hintTier);
      const output = await api.run(options);
      if (!isQueueLevel(built.spec)) {
        // A normal stage: the same report and the same deterministic run hash.
        if (
          hashHex(output.hash) !== inputHash ||
          reportBytes(output.report) !== reportBytes(report)
        )
          throw invalid();
        return;
      }
      const started = await api.queueStart(options);
      const finished = await api.queueFinish(started.epoch);
      if (
        finished.epoch !== started.epoch ||
        !queueModelMatches(finished.view, built.spec) ||
        finished.view.inputHash !== inputHash ||
        reportBytes(output.report) !== reportBytes(report) ||
        (report.pass && !queuePassed(finished.view))
      )
        throw invalid();
    };
    for (const pass of checked.stages) {
      const built = challenge.stages[pass.stageId];
      if (!built) throw invalid();
      await verify(built, pass.board, pass.report, pass.inputHash, pass.hintTier);
    }
    // A pending burn-in has no result to check. Its board was checked against
    // the last saved stage by validateProgress. Do not consume its first run.
    const burnIn = checked.burnIn;
    if (burnIn?.result) {
      const last = checked.stages.at(-1);
      const built = last && challenge.stages[last.stageId];
      if (!built) throw invalid();
      const spec = burnInLevel(built.spec, challenge.spec.burnIn);
      await verify(
        {
          ...built,
          // A Path burn-in runs from its own checked Path pack (<challenge>-burn-in).
          spec: spec.lab?.kind === "path" ? { ...spec, id: `${challenge.spec.id}-burn-in` } : spec,
        },
        burnIn.board,
        burnIn.result.report,
        burnIn.result.inputHash,
        0,
      );
    }
  } catch (cause) {
    if (cause instanceof Error && cause.message === "challenge.invalidProgress") throw cause;
    throw new Error("challenge.unavailable", { cause });
  } finally {
    simulator?.dispose();
  }
}
