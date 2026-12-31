import { partName } from "@cogore/board";
import type { MessageKey } from "@cogore/i18n";
import type {
  BoardSnapshot,
  BuiltLevel,
  LevelText,
  PartSpec,
  PlayerAnswer,
  TestReport,
} from "@cogore/schema";
import type { SimOutputSummary } from "@cogore/sim";
import { type CSSProperties, useEffect, useRef, useState } from "react";
import { Icon } from "../../components/Icon";
import type { ApiTypes } from "../../lib/api";
import { type Translate, useMessages } from "../../lib/i18n";
import {
  className,
  clock,
  metricName,
  metricScope,
  metricValue,
  targetText,
} from "../../lib/metrics";
import { ReportFigure } from "../figures/ReportFigure";
import { CoachHint } from "./CoachHint";
import { Count, reducedMotion } from "./Count";
import { causeText } from "./causes";
import { ReportHistograms, useHistograms } from "./Histograms";
import { firstHostFailure, hostLimit } from "./host-limits";
import { pathLimitLine, pathLimitName, pathLimitValues } from "./path-limits";
import { formatQuantity } from "./puzzles/scale";
import { ReportRivals } from "./Rivals";
import { causeKey, limitKey, uniqueKeys } from "./report-keys";
import { Bill } from "./Situation";
import { SyncStatus } from "./SyncStatus";
import { WorkedAnswer } from "./WorkedAnswer";
import { WorkerIsolation } from "./WorkerIsolation";

export { metricName, metricValue, targetText };

/** A star with round joins, drawn on a 16-unit grid. */
const pad =
  "M8 1.6L9.85 5.6L14.2 6.1L10.95 9.05L11.85 13.4L8 11.2L4.15 13.4L5.05 9.05L1.8 6.1L6.15 5.6Z";

/**
 * The win burst: 36 white sparks on fixed angles and distances, so every win looks
 * the same. At most 40 particles, 900 ms.
 */
const sparks = Array.from({ length: 36 }, (_, index) => ({
  angle: (index * 137.5) % 360,
  distance: 64 + ((index * 53) % 110),
  size: 3 + (index % 3) * 2,
  delay: (index % 6) * 24,
  tone: index % 3,
}));

/** A short burst of white sparks behind the result line on a pass. CSS draws nothing with reduced motion. */
function Burst() {
  return (
    <span className="report-burst" aria-hidden="true">
      {sparks.map((spark) => (
        <span
          key={spark.angle}
          data-tone={spark.tone}
          style={
            {
              "--angle": `${spark.angle}deg`,
              "--distance": `${spark.distance}px`,
              "--size": `${spark.size}px`,
              "--delay": `${spark.delay}ms`,
            } as CSSProperties
          }
        />
      ))}
    </span>
  );
}

/** Answer levels grade an answer, not a running system. */
const isAnswerLevel = (level: BuiltLevel) =>
  Boolean(level.spec.orderPuzzle || level.spec.estimate || level.spec.choose);

/** The first failed test second, or null when the run passed. */
function failedAt(output: SimOutputSummary, level: BuiltLevel): number | null {
  const report = output.report;
  if (report.pass || isAnswerLevel(level)) return null;
  const tick =
    report.targets
      .map((target) => target.firstFailedTick)
      .filter((value): value is number => value !== null)
      .sort((a, b) => a - b)[0] ??
    output.postmortem[0]?.tick ??
    null;
  return tick === null ? null : tick * level.spec.time.tickSeconds;
}

/**
 * The result in words. `assertive` gives the line for the screen reader announcement:
 * "Passed. 3 of 3 stars." or "Failed at 0:47. p99 latency 10.1 s. Target under 200 ms."
 */
export function resultLine(
  t: Translate,
  output: SimOutputSummary,
  level: BuiltLevel,
  assertive = false,
): string {
  const report = output.report;
  if (isAnswerLevel(level))
    return report.pass ? t("report.correctStars", { stars: report.stars }) : t("report.notYetLine");
  if (report.pass) return t("report.passedStars", { stars: report.stars });
  const at = failedAt(output, level);
  const target = report.targets.find((item) => !item.pass);
  const time = at === null ? "" : clock(at);
  if (!assertive || !target)
    return at === null ? t("report.failed") : t("report.failedAt", { time });
  return t("report.failedLine", {
    time: time || clock(0),
    metric: metricName(target.metric),
    value: metricValue(target.metric, target.measured, metricScope(level.spec)),
    target: targetText(target, undefined, metricScope(level.spec)),
  });
}

export interface PersonalBest {
  metric: "cost" | "p99" | "parts";
  now: number;
  was: number;
}

/** A better passing run than the last best on this device: "New best: cost 41 USD/mo, was 55". */
export function personalBest(
  before: ApiTypes["ProgressEntry"] | undefined,
  report: TestReport,
): PersonalBest | null {
  if (!before?.bestReport.pass || !report.pass) return null;
  if (report.costUsdMonth < before.bestCost - 1e-9)
    return { metric: "cost", now: report.costUsdMonth, was: before.bestCost };
  if (report.p99Ms < before.bestP99 - 1e-9)
    return { metric: "p99", now: report.p99Ms, was: before.bestP99 };
  if (report.parts < before.bestParts)
    return { metric: "parts", now: report.parts, was: before.bestParts };
  return null;
}

export function Report({
  output,
  level,
  words,
  next,
  best = null,
  xp = 0,
  dailyBack,
  solveSeconds,
  levelRef,
  close,
  replay,
  share,
  hint,
  partLabel,
  accountSync = false,
  uploadId = null,
  coach = null,
  answer = null,
  partType,
  bill = null,
}: {
  output: SimOutputSummary;
  level: BuiltLevel;
  words: LevelText;
  next: string | null;
  best?: PersonalBest | null;
  xp?: number;
  dailyBack?: (() => void) | undefined;
  /** Time from opening the level to this result, for the result line "PASSED 0:14". */
  solveSeconds?: number;
  levelRef?: string;
  /** Close the report. "board" also selects the part that broke first. */
  close: (focus: "submit" | "board") => void;
  replay: (tick: number, part?: string | null) => void;
  share?: () => void;
  hint: () => void;
  partLabel: (id: string | null) => string;
  accountSync?: boolean;
  /** The outbox entry of this run: the sync line names a practice save (RET-15). */
  uploadId?: string | null;
  /** The online coach for a failed build run (JEV-12b). */
  coach?: Parameters<typeof CoachHint>[0] | null;
  /** The graded answer, for feedback on an order puzzle. */
  answer?: PlayerAnswer | null;
  /** The catalog type of a part, for the figure of the part that broke first. */
  partType?: (id: string) => string | null;
  /** The board and the budget for the bill. Null hides the bill. */
  bill?: {
    board: Pick<BoardSnapshot, "parts" | "zones">;
    catalog: readonly PartSpec[];
    budget: number | null;
    label: (id: string) => string;
  } | null;
}) {
  const { t } = useMessages();
  const report = output.report;
  const answerLevel = isAnswerLevel(level);
  const histograms = useHistograms(
    !answerLevel && report.pass ? (levelRef ?? level.spec.id) : null,
  );
  // How many rows already sit in the right place, by the closest accepted order.
  const order = level.spec.orderPuzzle;
  const placed =
    order && answer?.type === "order"
      ? Math.max(
          ...[order.solution, ...order.alternativeSolutions].map(
            (solution) => solution.filter((step, index) => answer.steps[index] === step).length,
          ),
        )
      : null;
  const tick = level.spec.time.tickSeconds;
  const at = failedAt(output, level);
  const heading = useRef<HTMLHeadingElement>(null);
  const [settled, setSettled] = useState(reducedMotion);
  useEffect(() => {
    if (settled) return;
    const stop = () => setSettled(true);
    const events = ["pointerdown", "keydown", "wheel", "click"] as const;
    for (const event of events) document.addEventListener(event, stop, true);
    const timer = window.setTimeout(stop, 1250);
    return () => {
      window.clearTimeout(timer);
      for (const event of events) document.removeEventListener(event, stop, true);
    };
  }, [settled]);
  // The report moves focus to its heading, the result line (A11Y-05).
  useEffect(() => {
    heading.current?.focus({ preventScroll: true });
  }, []);
  const limitText = (textKey: string) =>
    textKey === "sim.limit.tuneControls" || textKey === "sim.limit.replicationTiming"
      ? t("report.limit.fixedSettings")
      : textKey === "sim.limit.fixedConnection"
        ? t("report.limit.fixedConnectionLine")
        : (pathLimitLine(textKey, t) ?? t("report.limit.general"));
  const limitName = (kind: string, textKey: string) =>
    textKey === "sim.limit.tuneControls" || textKey === "sim.limit.replicationTiming"
      ? t("report.limit.fixedSettings")
      : textKey === "sim.limit.fixedConnection"
        ? t("report.limit.fixedConnection")
        : (pathLimitName(textKey, t) ?? t(`report.limit.${kind}` as MessageKey));
  const verdict = answerLevel
    ? report.pass
      ? t("report.correct")
      : t("report.notYet")
    : report.pass
      ? t("report.passed")
      : t("report.failed");
  const host = firstHostFailure(report, t);
  const first = report.bottleneck?.chain.find((step) => step.partId);
  function summary() {
    if (answer?.type === "estimate" && level.spec.estimate)
      return t("play.estimate.compare", {
        value: formatQuantity(answer.value, answer.unit, true),
        answer: formatQuantity(level.spec.estimate.answer, answer.unit, true),
      });
    if (answer?.type === "choose")
      return t("play.choose.compare", {
        pick: words.options?.[answer.option] ?? t("report.option"),
      });
    if (order && placed !== null)
      return report.pass
        ? t("play.order.correct", { total: order.solution.length })
        : t("report.orderPlaced", { placed, total: order.solution.length });
    if (report.pass)
      return t("report.summary", {
        p99: metricValue("p99", report.p99Ms),
        cost: metricValue("cost", report.costUsdMonth),
      });
    if (host) return host.explanation;
    if (report.limits.some((limit) => limit.kind === "hostCapacity" && !limit.pass))
      return t("play.host.full");
    if (
      level.spec.id === "signal-01" &&
      !bill?.board.parts.some((part) => part.type === "cache.redis")
    )
      return t("play.fix.cache");
    if (level.spec.survive) {
      const n = at === null ? 0 : level.spec.survive.waves.filter((item) => item.at <= at).length;
      return n ? t("play.wave.failure", { n }) : t("play.fix.wave");
    }
    if (level.spec.type === "fix") {
      if (
        bill?.board.parts.some((part) => part.props.coalescing === false) &&
        report.targets.some((target) => target.metric === "cpuUtilization" && !target.pass)
      )
        return t("play.fix.cacheBurst");
      if (words.hints[0]) return words.hints[0];
    }
    if (level.spec.lab?.kind === "path" && level.spec.type === "tune") return t("play.fix.path");
    if (level.spec.type === "tune") {
      if (
        level.spec.given.parts.some((part) => "rateLimit" in part.props && "burst" in part.props) &&
        report.targets.some((target) => target.metric === "cpuUtilization" && !target.pass)
      )
        return t("play.fix.burst");
      return t("play.fix.tune");
    }
    if (report.limits.some((limit) => !limit.pass)) return t("play.fix.limit");
    if (first?.partId && first.metric === "cpu")
      return t("play.fix.overload", { part: partLabel(first.partId) });
    return words.hints[0] || t("play.fix.retry");
  }
  const consequence = <WorkedAnswer level={level} words={words} answer={answer} report={report} />;
  return (
    <section
      className="play-report"
      data-pass={report.pass ? "true" : "false"}
      data-stars={report.stars}
      data-settled={settled || undefined}
      aria-labelledby="play-report-title"
    >
      <header className="report-head">
        {report.pass && !settled && <Burst />}
        <div className="report-title">
          <h2 id="play-report-title" ref={heading} tabIndex={-1}>
            <span className="report-badge" aria-hidden="true">
              <Icon name={report.pass ? "pass" : "fail"} />
            </span>
            <span className="report-verdict">{verdict}</span>
            {at !== null ? (
              <span className="report-time tabular">
                {" "}
                {t("report.atTime", { time: clock(at) })}
              </span>
            ) : report.pass && solveSeconds !== undefined ? (
              <span className="report-time tabular"> {clock(solveSeconds)}</span>
            ) : null}
          </h2>
          <div className="report-sub">
            {report.pass && (
              <p
                className="report-pads"
                role="img"
                aria-label={t("report.stars", { stars: report.stars })}
              >
                {[1, 2, 3].map((star) => (
                  <svg
                    key={star}
                    viewBox="0 0 16 16"
                    data-on={star <= report.stars ? "true" : "false"}
                    aria-hidden="true"
                  >
                    <path d={pad} />
                  </svg>
                ))}
              </p>
            )}
            {report.pass && xp > 0 && (
              <Count
                className="report-xp tabular"
                fromValue={0}
                value={xp}
                duration={settled ? 0 : 540}
                format={(value) => t("play.win.xp", { count: Math.round(value) })}
              />
            )}
            <p className="report-summary">{summary()}</p>
          </div>
        </div>
        <button
          className="report-close"
          type="button"
          onClick={() => close("submit")}
          aria-label={t("report.close")}
        >
          <Icon name="close" />
        </button>
      </header>
      <div className="report-body">
        {best && (
          <p className="report-best tabular">
            {t(`report.best.${best.metric}` as MessageKey, {
              now:
                best.metric === "parts"
                  ? String(best.now)
                  : metricValue(best.metric === "cost" ? "cost" : "p99", best.now),
              was:
                best.metric === "parts"
                  ? String(best.was)
                  : metricValue(best.metric === "cost" ? "cost" : "p99", best.was),
            })}
          </p>
        )}
        {!answerLevel && (
          <ul className="report-targets">
            {report.targets.map((target, index) => (
              <li
                key={`${target.metric}:${target.class}:${target.min}:${target.max}`}
                data-pass={target.pass ? "true" : "false"}
                style={{ "--i": index / Math.max(1, report.targets.length - 1) } as CSSProperties}
              >
                <Icon name={target.pass ? "pass" : "fail"} />
                <span className="report-target-name">
                  {metricName(target.metric)}
                  {target.class && <small> · {className(target.class)}</small>}
                </span>
                <span className="report-target-value tabular">
                  {metricValue(target.metric, target.measured, metricScope(level.spec))}
                </span>
                <span className="report-target-goal">
                  {targetText(target, undefined, metricScope(level.spec))}
                </span>
              </li>
            ))}
            {report.limits
              .filter((limit) => !limit.pass)
              .map((limit, index, all) => {
                const display = hostLimit(limit, t) ?? pathLimitValues(limit, level, t);
                return (
                  <li key={uniqueKeys(all, limitKey)[index]} data-pass="false">
                    <Icon name="fail" />
                    <span className="report-target-name">
                      {limit.textKey === "sim.limit.workerIsolation" ? (
                        <WorkerIsolation partIds={limit.partIds.map((id) => partLabel(id))} />
                      ) : limit.textKey === "sim.limit.eventTargets" ? (
                        // The parts are gone from the board: the level file names their type.
                        t("sim.limit.eventTargets", {
                          ids: limit.partIds
                            .map((id) => {
                              const part = level.spec.given?.parts.find((item) => item.id === id);
                              return part ? partName(part.type) : id;
                            })
                            .join(", "),
                        })
                      ) : (
                        (hostLimit(limit, t)?.name ?? limitName(limit.kind, limit.textKey))
                      )}
                    </span>
                    <span className="report-target-value tabular">
                      {display?.value ??
                        (limit.measured === null
                          ? ""
                          : limit.kind === "budget"
                            ? metricValue("cost", limit.measured)
                            : t("report.count", { count: limit.measured }))}
                    </span>
                    <span className="report-target-goal">
                      {display?.goal ??
                        (limit.maximum !== null
                          ? limit.kind === "budget"
                            ? t("report.under", { value: metricValue("cost", limit.maximum) })
                            : t("report.atMost", { count: limit.maximum })
                          : "")}
                    </span>
                  </li>
                );
              })}
          </ul>
        )}
        {!answerLevel && output.postmortem.length > 0 && (
          <div className="report-causes">
            {/* The figure below is titled "What broke first", so the rows are the timeline. */}
            <h3>{report.pass ? t("report.brokeFirst") : t("report.timeline")}</h3>
            <ol>
              {[...output.postmortem]
                .sort((a, b) => a.tick - b.tick)
                .map((step, index, all) => (
                  <li key={uniqueKeys(all, causeKey)[index]}>
                    <button
                      type="button"
                      disabled={output.timeline.frameCount === 0}
                      onClick={() => replay(step.tick, step.partId)}
                    >
                      <span className="tabular">{clock(step.tick * tick)}</span>
                      <span>
                        {causeText(
                          t,
                          step,
                          partLabel(step.partId ?? step.connectionId),
                          limitText,
                          (metric) => {
                            const target = report.targets.find(
                              (item) => item.metric === metric && !item.pass,
                            );
                            return target
                              ? targetText(target, undefined, metricScope(level.spec))
                              : null;
                          },
                        )}
                      </span>
                    </button>
                  </li>
                ))}
            </ol>
          </div>
        )}
        {bill && !answerLevel && (
          <section className="report-bill" aria-labelledby="report-bill-title">
            <h3 id="report-bill-title">{t("play.situation.bill")}</h3>
            <Bill
              invoice={report.invoice}
              total={report.costUsdMonth}
              board={bill.board}
              catalog={bill.catalog}
              budget={bill.budget}
              checked
              label={bill.label}
            />
          </section>
        )}
        {histograms && <ReportHistograms data={histograms} report={report} t={t} />}
        {!answerLevel && <ReportRivals levelRef={levelRef ?? level.spec.id} />}
        {/* FIGURE SLOT (viz): the part that broke first, drawn after the report is readable. */}
        {!report.pass && !answerLevel && output.postmortem.length > 0 && (
          <ReportFigure steps={output.postmortem} tickSeconds={tick} partType={partType} t={t} />
        )}
        {!report.pass && !answerLevel && coach && <CoachHint {...coach} />}
        {answerLevel || !report.pass ? (
          <section className="report-why" aria-labelledby="report-why-title">
            <h3 id="report-why-title">
              {answerLevel
                ? report.pass
                  ? t("report.whyWorks")
                  : t("report.showAnswer")
                : t("report.whatHappened")}
            </h3>
            {consequence}
          </section>
        ) : (
          <details className="report-why">
            <summary>{t("report.whyWorks")}</summary>
            {consequence}
          </details>
        )}
        {/* The sync line sits above the actions, which stay at the bottom. */}
        {report.pass && accountSync && <SyncStatus uploadId={uploadId} />}
      </div>
      <div className="report-actions">
        {report.pass && dailyBack ? (
          <button className="btn btn-primary" type="button" onClick={dailyBack}>
            {t("daily.return")}
          </button>
        ) : report.pass ? (
          <a className="btn btn-primary" href={next ? `/play/${next}` : "/map"}>
            {next ? t("play.next") : t("play.win.map")}
          </a>
        ) : (
          <button
            className="btn btn-primary"
            type="button"
            onClick={() => close(answerLevel ? "submit" : "board")}
          >
            {answerLevel ? t("report.tryAgain") : t("report.fixIt")}
          </button>
        )}
        {report.pass && share ? (
          <button
            className="btn btn-text"
            type="button"
            onClick={(event) => {
              event.currentTarget.focus();
              share();
            }}
          >
            {t("play.share")}
            <Icon name="share" />
          </button>
        ) : !report.pass ? (
          <button className="btn btn-text" type="button" onClick={hint}>
            {t("play.hint")}
          </button>
        ) : null}
        {!answerLevel && (
          <button
            className="btn btn-text"
            type="button"
            disabled={output.timeline.frameCount === 0}
            onClick={() => replay(0)}
          >
            {t("report.replay")}
          </button>
        )}
        {report.pass && (
          <button className="btn btn-text" type="button" onClick={() => close("submit")}>
            {t("report.improve")}
          </button>
        )}
      </div>
    </section>
  );
}
