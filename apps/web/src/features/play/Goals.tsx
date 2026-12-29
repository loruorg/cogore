import type { MessageKey } from "@cogore/i18n";
import type { BuiltLevel, Metric, TestReport } from "@cogore/schema";
import { useEffect, useId, useRef, useState } from "react";
import { Icon } from "../../components/Icon";
import { type Translate, useMessages } from "../../lib/i18n";
import { metricName, metricScope, metricValue, targetText } from "../../lib/metrics";
import { Count, reducedMotion } from "./Count";

/** Metrics with a one-line meaning. Other goals show no meaning line. */
const meanings: Partial<Record<Metric | "budget", MessageKey>> = {
  p99: "play.meaning.p99",
  p50: "play.meaning.p50",
  errorRate: "play.meaning.errorRate",
  budget: "play.meaning.budget",
  cost: "play.meaning.budget",
  throughput: "play.meaning.throughput",
  availability: "play.meaning.availability",
  cpuUtilization: "play.meaning.cpuUtilization",
  lostWrites: "play.meaning.lostWrites",
  completionTime: "play.meaning.completionTime",
  freshness: "play.meaning.freshness",
  queueLag: "play.meaning.queueLag",
  dataMismatches: "play.meaning.dataMismatches",
  duplicates: "play.meaning.duplicates",
  sloTime: "play.meaning.sloTime",
  splitBrainWrites: "play.meaning.splitBrainWrites",
  staleReads: "play.meaning.staleReads",
  hitRatio: "play.meaning.hitRatio",
  rto: "play.meaning.rto",
  rpo: "play.meaning.rpo",
  outOfOrder: "play.meaning.outOfOrder",
  detectionTime: "play.meaning.detectionTime",
};

/** The one-line meaning of a goal metric, or null. */
export function goalMeaning(metric: string, t: Translate): string | null {
  const key = meanings[metric as Metric];
  return key ? t(key) : null;
}

export interface GoalRow {
  key: string;
  metric: string;
  name: string;
  goal: string;
  value: number | null;
  pass: boolean | null;
}

/** The goal rows of a level: its targets, then the budget. */
export function goalRows(
  level: BuiltLevel,
  report: TestReport | null,
  t: Translate,
  budget = level.spec.limits.budgetUsdPerMonth,
): GoalRow[] {
  const scope = metricScope(level.spec);
  const rows: GoalRow[] = level.spec.targets.map((target) => {
    const result = report?.targets.find(
      (item) =>
        item.metric === target.metric &&
        item.class === target.class &&
        item.min === target.min &&
        item.max === target.max,
    );
    return {
      key: `${target.metric}:${target.class}:${target.min}:${target.max}`,
      metric: target.metric,
      name: metricName(target.metric),
      goal: targetText(target, undefined, scope),
      value: result ? result.measured : null,
      pass: result ? result.pass : null,
    };
  });
  if (budget !== null)
    rows.push({
      key: "budget",
      metric: "cost",
      name: metricName("cost"),
      goal: t("report.under", { value: metricValue("cost", budget) }),
      value: report ? report.costUsdMonth : null,
      pass: report ? report.costUsdMonth <= budget + 1e-9 : null,
    });
  return rows;
}

/**
 * The level's targets as chips: glyph, name, the live value and the target. Hover,
 * focus or a tap shows one line that says what the goal measures. A value counts to its new
 * number, and a chip pops once when its state changes.
 */
export function Goals({
  level,
  report,
  testing,
  budget,
}: {
  level: BuiltLevel;
  report: TestReport | null;
  testing: boolean;
  /** The budget for this wave. Default: the level budget. */
  budget?: number | null;
}) {
  const { t } = useMessages();
  const id = useId();
  const rows = goalRows(level, report, t, budget);
  const [active, setActive] = useState<string | null>(null);
  const met = rows.filter((row) => row.pass).length;
  const scope = metricScope(level.spec);
  const shown = rows.find((row) => row.key === active);
  const tip = shown ? goalMeaning(shown.metric, t) : null;
  return (
    <section className="goals" aria-labelledby={`${id}-title`} data-testing={testing || undefined}>
      <h2 id={`${id}-title`} className="sr-only">
        {t("play.goals")}
      </h2>
      <p className="goals-count sr-only">
        {testing
          ? t("play.testing")
          : report
            ? t("play.goalsMet", { met, total: rows.length })
            : t("play.notTested")}
      </p>
      <ul>
        {rows.map((row, index) => (
          <GoalChip
            key={row.key}
            row={row}
            index={index}
            scope={scope}
            meaningId={goalMeaning(row.metric, t) ? `${id}-m${index}` : undefined}
            active={active === row.key}
            setActive={(on) =>
              setActive((value) => (on ? row.key : value === row.key ? null : value))
            }
            t={t}
          />
        ))}
      </ul>
      {rows.map((row, index) => {
        const meaning = goalMeaning(row.metric, t);
        return meaning ? (
          <span key={row.key} id={`${id}-m${index}`} className="sr-only">
            {meaning}
          </span>
        ) : null;
      })}
      {tip && (
        <p className="goal-tip" aria-hidden="true">
          <strong>{shown?.name}</strong> {tip}
        </p>
      )}
    </section>
  );
}

function GoalChip({
  row,
  index,
  scope,
  meaningId,
  active,
  setActive,
  t,
}: {
  row: GoalRow;
  index: number;
  scope: ReturnType<typeof metricScope>;
  meaningId: string | undefined;
  active: boolean;
  setActive: (on: boolean) => void;
  t: Translate;
}) {
  const state = row.pass === null ? "idle" : row.pass ? "pass" : "fail";
  const chip = useRef<HTMLButtonElement>(null);
  const last = useRef(state);
  // One 1.06 pop when the state changes. Reduced motion keeps the color change.
  useEffect(() => {
    if (last.current === state) return;
    last.current = state;
    if (state === "idle" || reducedMotion()) return;
    chip.current?.animate(
      [{ transform: "scale(1)" }, { transform: "scale(1.06)" }, { transform: "scale(1)" }],
      { duration: 260, delay: index * 60, easing: "cubic-bezier(0.16, 1, 0.3, 1)" },
    );
  }, [state, index]);
  return (
    <li data-state={state} data-goal={row.key === "budget" ? "budget" : undefined}>
      <button
        ref={chip}
        className="goal-chip"
        type="button"
        aria-describedby={meaningId}
        onPointerEnter={(event) => {
          if (event.pointerType === "mouse") setActive(true);
        }}
        onPointerLeave={(event) => {
          if (event.pointerType === "mouse") setActive(false);
        }}
        onFocus={(event) => {
          if (event.currentTarget.matches(":focus-visible")) setActive(true);
        }}
        onBlur={() => setActive(false)}
        onClick={() => setActive(!active)}
      >
        <span className="goal-mark">
          {row.pass === null ? (
            <span className="goal-dot" />
          ) : (
            <Icon
              name={row.pass ? "pass" : "fail"}
              label={row.pass ? t("play.goalMet") : t("play.goalNotMet")}
            />
          )}
        </span>
        <span className="goal-name">{row.name}</span>
        <Count
          className="goal-value tabular"
          value={row.value}
          format={(value) => metricValue(row.metric, value, scope)}
        />
        <span className="goal-target">{row.goal}</span>
      </button>
    </li>
  );
}
