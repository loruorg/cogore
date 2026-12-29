import { useEffect, useState } from "react";
import { type ApiTypes, api, result } from "../../lib/api";
import { accountsEnabled } from "../../lib/features";
import type { Translate } from "../../lib/i18n";

type Goal = ApiTypes["WeeklyGoal"];
const step = 24;

/** The pads to show: the goal size (3 or 5) and the filled count, or null when off. */
export function goalView(goal: Goal | null): { days: 3 | 5; count: number; met: boolean } | null {
  const days = goal?.days === 3 || goal?.days === 5 ? goal.days : null;
  if (!goal || !days) return null;
  const count = Math.min(Math.max(0, goal.activeDays), days);
  return { days, count, met: goal.met || count >= days };
}

/**
 * RET-18: the signed-in player's weekly goal. Guests, offline pages and errors get null,
 * so the Daily shows no pads. `revision` asks again after each new result.
 */
export function useWeeklyGoal(userId: string | null, online: boolean, revision: number) {
  const [goal, setGoal] = useState<{ userId: string; value: Goal } | null>(null);
  // biome-ignore lint/correctness/useExhaustiveDependencies: Each new result can add an active day.
  useEffect(() => {
    if (!accountsEnabled || !userId || !online) return;
    let cancelled = false;
    void api
      .GET("/v1/me/weekly-goal", { cache: "no-store", signal: AbortSignal.timeout(10_000) })
      .then(result)
      .then((value) => {
        if (!cancelled) setGoal({ userId, value });
      })
      .catch(() => {
        if (!cancelled) setGoal(null);
      });
    return () => {
      cancelled = true;
    };
  }, [userId, online, revision]);
  return goal && online && goal.userId === userId ? goal.value : null;
}

/**
 * The weekly goal as 3 or 5 round pads on one trace, plus one plain line. A filled pad is
 * an active day of this UTC week. The pads are an extra: the line carries the meaning.
 */
export function WeeklyGoalPads({ goal, t }: { goal: Goal | null; t: Translate }) {
  const view = goalView(goal);
  if (!view) return null;
  const { days, count, met } = view;
  const width = (days - 1) * step + 18;
  const slots = Array.from({ length: days }, (_, index) => index + 1);
  return (
    <div className="daily-fact daily-goal" data-weekly-goal={days} data-met={met || undefined}>
      <svg
        className="daily-goal-pads"
        viewBox={`0 0 ${width} 18`}
        width={width}
        height={18}
        aria-hidden="true"
        focusable="false"
      >
        <path className="daily-goal-trace" d={`M9 9H${width - 9}`} />
        <path
          className="daily-goal-trace daily-goal-trace-on"
          d={count > 1 ? `M9 9H${(count - 1) * step + 9}` : "M9 9H9"}
        />
        {slots.map((day) => (
          <circle
            key={day}
            className="daily-goal-pad"
            cx={(day - 1) * step + 9}
            cy={9}
            r={7}
            data-on={day <= count}
          />
        ))}
      </svg>
      <p className="daily-goal-line">
        {t(met ? "weeklyGoal.met" : "weeklyGoal.progress", { count, days })}
      </p>
    </div>
  );
}
