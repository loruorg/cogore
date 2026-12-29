import { BoardModel, simulationSnapshot } from "@cogore/board";
import type { CorePack, LevelText } from "@cogore/schema";
import { createSimulator, type SimulatorClient } from "@cogore/sim";
import { useEffect, useMemo, useRef, useState } from "react";
import { api, mutation, result } from "../../lib/api";
import { feedback } from "../../lib/feedback";
import type { Locale, Translate } from "../../lib/i18n";
import { metricValue } from "../../lib/metrics";
import { BoardControls } from "../board/Board";
import { boardLabels } from "../board/labels";
import { runFeedback } from "../play/run-feedback";
import { useSyncedBoard } from "../room/synced-board";
import { catalogOf } from "./content";
import type { Duel } from "./data";

/**
 * The player's own duel board. Edits go through the private duel document (the server
 * keeps a timed log). Submit stores the edits, checks the board on this device, sends
 * the run for the server check and then names it on the duel socket.
 */
export function DuelBoard({
  duel,
  pack,
  text,
  locked,
  submit,
  t,
  locale,
}: {
  duel: Duel;
  pack: CorePack;
  text: LevelText | undefined;
  locked: boolean;
  submit: (runId: string) => void;
  t: Translate;
  locale: Locale;
}) {
  const level = pack.levels[duel.levelRef];
  const labels = useMemo(() => boardLabels(t, locale), [t, locale]);
  const started = useRef(Date.now());
  const sim = useRef<SimulatorClient | null>(null);
  const [busy, setBusy] = useState(false);
  const [sent, setSent] = useState<{ pass: boolean; p99: number; cost: number } | null>(null);
  const [error, setError] = useState(false);
  const boardId = duel.myBoardId ?? null;
  const { state, model, provider, failed } = useSyncedBoard({
    docId: level ? boardId : null,
    token: async () =>
      result(
        await api.POST("/v1/boards/{id}/token", {
          ...mutation,
          params: { ...mutation.params, path: { id: boardId ?? "" } },
          signal: AbortSignal.timeout(15_000),
        }),
      ),
    makeModel: (doc) => (level ? new BoardModel(doc, catalogOf(pack), level.spec, feedback) : null),
  });
  useEffect(() => {
    if (model) model.editingEnabled.value = !locked && state === "connected";
  }, [model, locked, state]);
  useEffect(
    () => () => {
      sim.current?.dispose();
      sim.current = null;
    },
    [],
  );
  if (!level) return <p role="alert">{t("duel.board.missingLevel")}</p>;
  const send = async () => {
    if (!model || !provider || busy || locked) return;
    feedback("run");
    setBusy(true);
    setError(false);
    try {
      await provider.flush();
      const board = simulationSnapshot(model.doc);
      const prices = pack.prices[level.spec.priceTable];
      if (!prices) throw new Error("prices");
      sim.current ??= createSimulator();
      await sim.current.api.load(level.spec, prices, board.catalogVersion ?? pack.catalog.version);
      await sim.current.api.setBoard(board);
      // The server checks duel runs with the duel's practice seed (a decimal u64 string).
      const output = await sim.current.api.run({
        seed: duel.practiceSeed,
        par: level.par,
        visual: false,
        timeline: false,
      });
      const run = result(
        await api.POST("/v1/runs", {
          ...mutation,
          signal: AbortSignal.timeout(30_000),
          body: {
            levelRef: duel.levelRef,
            board,
            seed: duel.practiceSeed,
            mode: "duel",
            clientReport: output.report,
            durationMs: Math.max(0, Date.now() - started.current),
          },
        }),
      );
      submit(run.id);
      runFeedback(output);
      setSent({
        pass: output.report.pass,
        p99: output.report.p99Ms,
        cost: output.report.costUsdMonth,
      });
    } catch {
      setError(true);
    } finally {
      setBusy(false);
    }
  };
  const title = text?.title ?? duel.levelRef;
  return (
    <div className="duel-play">
      <div className="duel-brief">
        <h2>{title}</h2>
        {text?.brief && <p>{text.brief}</p>}
      </div>
      <div className="duel-board">
        {model ? (
          <BoardControls
            model={model}
            save={async () => {}}
            title={title}
            allowedParts={level.spec.limits.allowedParts}
            fixedTopology={level.spec.type === "tune"}
            span={level.spec.span}
            labels={labels}
            primaryActions={false}
            fileMenu={() => null}
            linkLock={
              level.spec.limits.linkLock
                ? { lock: level.spec.limits.linkLock, given: level.spec.given }
                : null
            }
          />
        ) : (
          <p className="duel-quiet" role={failed ? "alert" : "status"}>
            {t(failed ? "duel.board.failed" : "duel.board.opening")}
          </p>
        )}
      </div>
      <div className="duel-actions">
        <button
          type="button"
          className="btn btn-primary"
          disabled={!model || busy || locked || state !== "connected"}
          onClick={() => void send()}
        >
          {t(busy ? "duel.board.sending" : "duel.board.submit")}
        </button>
        <p className="duel-quiet" role="status">
          {state === "offline" || state === "connecting"
            ? t("duel.board.reconnecting")
            : sent
              ? t(sent.pass ? "duel.board.sentPass" : "duel.board.sentFail", {
                  p99: metricValue("p99", sent.p99),
                  cost: metricValue("cost", sent.cost),
                })
              : t("duel.board.help")}
        </p>
        {error && (
          <p className="duel-quiet" role="alert">
            {t("duel.board.sendFailed")}
          </p>
        )}
      </div>
    </div>
  );
}
