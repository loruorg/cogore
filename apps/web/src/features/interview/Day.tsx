import { useEffect, useState } from "react";
import type { Translate } from "../../lib/i18n";
import type { DayCase } from "./data";
import { Figure } from "./Stage";
import { dayHref, dayScores, storeDay } from "./schedule";

export function DayResult({ day, scores, t }: { day: DayCase[]; scores: number[]; t: Translate }) {
  const points = Math.round((scores.reduce((a, b) => a + b, 0) * 100) / scores.length);
  return (
    <section className="day-result">
      <h2>{t("interview.room.dayResult")}</h2>
      <p>{t("interview.room.average", { points })}</p>
      <dl className="case-pairs">
        {day.map((item, index) => (
          <div key={item.id}>
            <dt>{item.title}</dt>
            <dd className="tabular">{Math.round((scores[index] ?? 0) * 100)}/100</dd>
          </div>
        ))}
      </dl>
    </section>
  );
}

export function DayStart({ day, t }: { day: DayCase[]; t: Translate }) {
  const [scores, setScores] = useState<number[]>([]);
  const [failed, setFailed] = useState(false);
  useEffect(() => {
    setScores(dayScores());
  }, []);
  const current = day[scores.length];
  const target = current ?? day[0];
  if (!target) return null;
  return (
    <details className="room-details day-start">
      <summary>{t("interview.room.day")}</summary>
      <p className="case-muted">
        {t("interview.room.dayLead", { minutes: day.reduce((sum, item) => sum + item.minutes, 0) })}
      </p>
      {current ? (
        <ol>
          {day.map((item, index) => (
            <li key={item.id} aria-current={index === scores.length ? "step" : undefined}>
              <Figure kind={item.kind} />
              <span>{item.title}</span>
              <span className="tabular">
                {index < scores.length
                  ? `${Math.round((scores[index] ?? 0) * 100)}/100`
                  : t("interview.minutes", { minutes: item.minutes })}
              </span>
            </li>
          ))}
        </ol>
      ) : (
        <DayResult day={day} scores={scores} t={t} />
      )}
      <a
        className="btn btn-secondary"
        href={dayHref(target)}
        onClick={(event) => {
          if (!storeDay(current ? scores : [])) {
            event.preventDefault();
            setFailed(true);
          }
        }}
      >
        {t(current && scores.length ? "interview.room.dayResume" : "interview.room.dayStart")}
      </a>
      {failed && <p role="alert">{t("interview.room.dayFailed")}</p>}
    </details>
  );
}
