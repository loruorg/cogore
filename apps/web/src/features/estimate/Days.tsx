import { outcome, questionOfDay, shiftDay } from "@cogore/study/estimate";
import { Icon } from "../../components/Icon";
import type { Translate } from "../../lib/i18n";
import { linkFor } from "./hints";
import type { History } from "./history";

const date = new Intl.DateTimeFormat("en-US", {
  timeZone: "UTC",
  day: "numeric",
  month: "short",
  year: "numeric",
});
const weekday = new Intl.DateTimeFormat("en-US", { timeZone: "UTC", weekday: "short" });

export function DateLinks({ day, today, t }: { day: string; today: string; t: Translate }) {
  return (
    <div className="est-date">
      <a href={linkFor(shiftDay(day, -1))} aria-label={t("estimate.previous")}>
        <Icon name="back" />
      </a>
      <time dateTime={day}>{t("estimate.date", { date: date.format(Date.parse(day)) })}</time>
      {day !== today && (
        <>
          <a href={linkFor(shiftDay(day, 1))} aria-label={t("estimate.next")}>
            <Icon name="forward" />
          </a>
          <span>{t("estimate.practice")}</span>
          <a href="/estimate">{t("estimate.today")}</a>
        </>
      )}
    </div>
  );
}

export function Days({ history, day, t }: { history: History; day: string; t: Translate }) {
  return (
    <nav className="est-week" aria-label={t("estimate.week")}>
      {Array.from(history, ([dateKey, guesses]) => {
        const result = guesses.length
          ? outcome(guesses, questionOfDay(dateKey).answer)
          : "unplayed";
        const state = result === "open" ? "started" : result;
        const label = `${date.format(Date.parse(dateKey))} · ${t(`estimate.${state}`)}`;
        return (
          <a
            key={dateKey}
            href={linkFor(dateKey)}
            aria-current={dateKey === day ? "date" : undefined}
            aria-label={label}
            title={label}
            data-state={state}
          >
            <span>{weekday.format(Date.parse(dateKey))}</span>
            <span className="mono">
              {state === "miss" ? (
                <Icon name="fail" />
              ) : state === "hit" || state === "bullseye" ? (
                <Icon name="pass" />
              ) : (
                Number(dateKey.slice(-2))
              )}
            </span>
          </a>
        );
      })}
    </nav>
  );
}
