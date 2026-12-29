import type { WorkQueueView } from "@cogore/schema";
import { useEffect, useRef, useState } from "react";
import { type ChallengeMessage, QueueState } from "../QueueState";
import { createHistoryClient, downloadHistory, findHistoryEntry, historyAvailable } from "./client";
import { historyOwnerLock, readHistoryPage, readHistoryRecord } from "./store";
import type { SavedHistory } from "./types";
import "./history.css";

export type HistoryKey =
  | "history.title"
  | "history.readOnly"
  | "history.empty"
  | "history.attempt"
  | "history.version"
  | "history.open"
  | "history.saveOffline"
  | "history.unavailable"
  | "history.pending"
  | "history.replay"
  | "history.close"
  | "history.next"
  | "history.event"
  | "history.more"
  | "history.refresh"
  | "history.loading"
  | "history.invalid"
  | "history.changed"
  | "history.stage"
  | "history.savedStars"
  | "history.final"
  | "history.passed"
  | "history.failed"
  | "history.identity";
export interface HistoryProps {
  ownerId: string | null;
  held: boolean;
  ready: boolean;
  current: { contentVersion: string; simVersion: string };
  t: (key: HistoryKey) => string;
  queueT: ChallengeMessage;
}

/** This component has no current-progress or submission callback. */
export function ChallengeHistory(props: HistoryProps) {
  return <HistorySession key={`${props.ownerId ?? "guest"}:${props.held}`} {...props} />;
}
function HistorySession({ ownerId, held, ready, current, t, queueT }: HistoryProps) {
  const [rows, setRows] = useState<SavedHistory[]>([]),
    [next, setNext] = useState<string | null>(null);
  const [loaded, setLoaded] = useState(false),
    [selected, setSelected] = useState<SavedHistory | null>(null);
  const [available, setAvailable] = useState(false),
    [busy, setBusy] = useState(false),
    [error, setError] = useState<HistoryKey | null>(null);
  const [view, setView] = useState<WorkQueueView | null>(null),
    [largest, setLargest] = useState(0);
  const client = useRef<ReturnType<typeof createHistoryClient> | null>(null),
    generation = useRef(0),
    working = useRef(false),
    focusGeneration = useRef<number | null>(null),
    replayHeading = useRef<HTMLHeadingElement | null>(null),
    abort = useRef(new AbortController());
  useEffect(
    () => () => {
      generation.current++;
      working.current = false;
      focusGeneration.current = null;
      abort.current.abort();
      client.current?.dispose();
    },
    [],
  );
  useEffect(() => {
    if (view && focusGeneration.current === generation.current) {
      focusGeneration.current = null;
      replayHeading.current?.focus();
      replayHeading.current?.scrollIntoView({ block: "start", behavior: "auto" });
    }
  }, [view]);
  const action = async (run: (captured: number) => Promise<void>) => {
    if (held || !ready || working.current) return;
    working.current = true;
    const captured = ++generation.current;
    setBusy(true);
    setError(null);
    try {
      await run(captured);
    } catch (cause) {
      if (captured === generation.current) {
        client.current?.close();
        setView(null);
        setAvailable(false);
        const key = cause instanceof Error ? cause.message : "";
        setError(
          key === "history.invalid" || key === "history.changed" || key === "history.pending"
            ? key
            : "history.unavailable",
        );
      }
    } finally {
      if (captured === generation.current) {
        working.current = false;
        setBusy(false);
      }
    }
  };
  const list = (after: string | null) =>
    action(async (captured) => {
      const page = await readHistoryPage(ownerId, after);
      if (captured !== generation.current) return;
      setRows(
        page.rows.filter(
          (row) =>
            row.historical ||
            row.contentVersion !== current.contentVersion ||
            row.simVersion !== current.simVersion,
        ),
      );
      setNext(page.next);
      setLoaded(true);
    });
  const select = (row: SavedHistory) =>
    action(async (captured) => {
      client.current?.dispose();
      client.current = null;
      setView(null);
      setAvailable(false);
      const saved = await readHistoryRecord(ownerId, row.key);
      if (captured !== generation.current) return;
      setSelected(saved);
      const entry = findHistoryEntry(saved);
      if (!entry) return;
      const checked = await historyAvailable(entry, abort.current.signal);
      await historyOwnerLock(ownerId, async () => {});
      if (captured === generation.current) setAvailable(checked);
    });
  const save = () =>
    action(async (captured) => {
      if (!selected) return;
      const entry = findHistoryEntry(selected);
      if (!entry) return;
      await historyOwnerLock(ownerId, async () => {});
      const checked = await downloadHistory(entry, abort.current.signal);
      await historyOwnerLock(ownerId, async () => {});
      if (captured === generation.current) setAvailable(checked);
    });
  const replay = (ordinal: number) =>
    action(async (captured) => {
      if (!selected || !available) return;
      client.current?.dispose();
      client.current = createHistoryClient(ownerId);
      setView(null);
      const reply = await client.current.open(selected, ordinal);
      if (captured === generation.current) {
        focusGeneration.current = captured;
        setView(reply.view);
        setLargest(0);
      }
    });
  const command = (kind: "step" | "scrub", value: number) =>
    action(async (captured) => {
      if (!client.current) return;
      const reply = await client.current.command(kind, value);
      if (captured === generation.current) {
        setView(reply.view);
        setLargest((previous) => Math.max(previous, reply.view.result.cursor));
      }
    });
  return (
    <details
      className="challenge-history"
      onToggle={(event) => {
        if (event.currentTarget.open && !loaded && !held && ready) void list(null);
      }}
    >
      <summary>{t("history.title")}</summary>
      <p>{t("history.readOnly")}</p>
      <noscript>
        <p>{t("history.unavailable")}</p>
      </noscript>
      {held || !ready ? (
        <p>{t("history.loading")}</p>
      ) : (
        <>
          <div className="history-actions">
            <button type="button" disabled={busy} onClick={() => void list(null)}>
              {t("history.refresh")}
            </button>
            {next && (
              <button type="button" disabled={busy} onClick={() => void list(next)}>
                {t("history.more")}
              </button>
            )}
          </div>
          {loaded && rows.length === 0 && <p>{t("history.empty")}</p>}
          <ol className="history-attempts">
            {rows.map((row, index) => (
              <li key={row.key}>
                <div>
                  <strong>
                    {t("history.attempt")} {index + 1}
                  </strong>
                  <span>
                    {t("history.version")}: {row.simVersion}
                  </span>
                </div>
                <button type="button" disabled={busy} onClick={() => void select(row)}>
                  {t("history.open")}
                </button>
              </li>
            ))}
          </ol>
          {selected && (
            <section className="history-record" aria-label={t("history.open")}>
              <details>
                <summary>{t("history.identity")}</summary>
                <dl>
                  <dt>{t("history.attempt")}</dt>
                  <dd>
                    <code>{selected.attemptId}</code>
                  </dd>
                  <dt>{t("history.version")}</dt>
                  <dd>
                    <code>
                      {selected.contentVersion} / {selected.simVersion}
                    </code>
                  </dd>
                </dl>
              </details>
              {!available && <p role="status">{t("history.unavailable")}</p>}
              {!available && findHistoryEntry(selected) && (
                <button type="button" disabled={busy} onClick={() => void save()}>
                  {t("history.saveOffline")}
                </button>
              )}
              <ol className="history-stages">
                {selected.stages.map((stage) => (
                  <li key={stage.ordinal}>
                    <span>
                      {t("history.stage")} {stage.ordinal}: {t("history.savedStars")} {stage.stars}
                      /3
                    </span>
                    {available && (
                      <button
                        type="button"
                        disabled={busy}
                        onClick={() => void replay(stage.ordinal)}
                      >
                        {t("history.replay")}
                      </button>
                    )}
                  </li>
                ))}
              </ol>
              {selected.final && (
                <div className="history-final">
                  <strong>{t("history.final")}</strong>
                  {selected.final.pending ? (
                    <p>{t("history.pending")}</p>
                  ) : (
                    <>
                      <span>
                        {t(selected.final.passed ? "history.passed" : "history.failed")}:{" "}
                        {t("history.savedStars")} {selected.final.stars}/3
                      </span>
                      {available && (
                        <button type="button" disabled={busy} onClick={() => void replay(7)}>
                          {t("history.replay")}
                        </button>
                      )}
                    </>
                  )}
                </div>
              )}
              {view && (
                <div className="history-replay">
                  <h2 className="history-replay-title" ref={replayHeading} tabIndex={-1}>
                    {t("history.replay")}
                  </h2>
                  <div className="history-actions">
                    <button type="button" disabled={busy} onClick={() => void command("step", 1)}>
                      {t("history.next")}
                    </button>
                    <button
                      type="button"
                      onClick={() => {
                        generation.current++;
                        working.current = false;
                        focusGeneration.current = null;
                        client.current?.close();
                        setView(null);
                        setBusy(false);
                      }}
                    >
                      {t("history.close")}
                    </button>
                  </div>
                  <label>
                    {t("history.event")}: {view.result.cursor}
                    <input
                      type="range"
                      min={0}
                      max={largest}
                      step={1}
                      value={view.result.cursor}
                      disabled={busy || largest === 0}
                      onChange={(event) => void command("scrub", Number(event.currentTarget.value))}
                    />
                  </label>
                  <QueueState
                    result={view.result}
                    t={queueT}
                    onScrub={(cursor) => void command("scrub", cursor)}
                    busy={busy}
                  />
                </div>
              )}
            </section>
          )}
          <p role="status" aria-live="polite">
            {busy ? t("history.loading") : error ? t(error) : ""}
          </p>
        </>
      )}
    </details>
  );
}
