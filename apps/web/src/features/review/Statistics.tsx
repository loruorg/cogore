import {
  dayAfter,
  dayStart,
  forecast,
  isLeech,
  type ReviewItem,
  type ReviewLog,
  retention,
} from "@cogore/study/review";
import { type CSSProperties, useEffect, useState } from "react";
import { readReviewLog } from "../../state/study-review";
import type { PanelProps } from "./ManagePanel";

export function Statistics({ companion, data, t, tag }: PanelProps) {
  const [log, setLog] = useState<ReviewLog[] | null>(null);
  useEffect(() => void readReviewLog().then(setLog), []);
  const now = Date.now();
  const days = forecast(data.items, now);
  const top = Math.max(1, ...days);
  const total = days.reduce((sum, count) => sum + count, 0);
  const percent = new Intl.NumberFormat(tag, { style: "percent" });
  const weekday = new Intl.DateTimeFormat(tag, { weekday: "short" });
  const date = new Intl.DateTimeFormat(tag, { weekday: "long", day: "numeric", month: "long" });
  const start = dayStart(now);
  const kept = retention(log ?? [], now);
  const track = new Map(data.graph.lessons.map((lesson) => [lesson.id, lesson.track]));
  const trackOf = (item: ReviewItem) => track.get(item.lesson ?? "");
  const rows = [...data.graph.tracks, { id: undefined, title: t("review.stats.other") }].flatMap(
    ({ id, title }) => {
      const items = data.items.filter((item) => trackOf(item) === id);
      if (!items.length) return [];
      const seen = retention(
        (log ?? []).filter((entry) => entry.track === id),
        now,
      );
      return [
        { title, cards: items.length, hard: items.filter((i) => isLeech(i.schedule)).length, seen },
      ];
    },
  );
  if (!data.items.length)
    return (
      <div className="review-empty">
        {companion}
        <p>{t("review.stats.none")}</p>
        <a className="btn btn-primary btn-lg" href="/paths">
          {t("review.choosePath")}
        </a>
      </div>
    );
  return (
    <div className="review-panel review-stats">
      <section aria-labelledby="stats-days">
        <h2 id="stats-days">{t("review.stats.today", { count: days[0] ?? 0 })}</h2>
        <p>{t("review.stats.forecast", { count: total })}</p>
        <ol className="review-chart">
          {days.map((count, index) => {
            const at = dayAfter(start, index);
            return (
              <li key={at} aria-label={`${date.format(at)}: ${count}`}>
                <span aria-hidden="true">{count}</span>
                <span aria-hidden="true" style={{ "--size": count / top } as CSSProperties} />
                <span aria-hidden="true">{weekday.format(at)}</span>
              </li>
            );
          })}
        </ol>
      </section>
      <section aria-labelledby="stats-kept">
        <h2 id="stats-kept">
          {kept.kept === null
            ? t("review.stats.noRetention")
            : t("review.stats.retention", { value: percent.format(kept.kept) })}
        </h2>
        <p>
          {kept.kept === null
            ? t("review.stats.noRetentionLead")
            : t("review.stats.retentionLead", {
                count: kept.reviews,
                target: percent.format(data.settings.retention),
              })}
        </p>
      </section>
      <section aria-labelledby="stats-tracks">
        <h2 id="stats-tracks">{t("review.stats.tracks")}</h2>
        <table>
          <thead>
            <tr>
              <th scope="col">{t("review.stats.track")}</th>
              <th scope="col">{t("review.stats.cards")}</th>
              <th scope="col">{t("review.stats.kept")}</th>
              <th scope="col">{t("review.stats.hard")}</th>
            </tr>
          </thead>
          <tbody>
            {rows.map(({ title, cards, hard, seen }) => (
              <tr key={title}>
                <th scope="row">{title}</th>
                <td>{cards}</td>
                <td>{seen.kept === null ? t("review.stats.empty") : percent.format(seen.kept)}</td>
                <td>{hard}</td>
              </tr>
            ))}
          </tbody>
        </table>
      </section>
    </div>
  );
}
