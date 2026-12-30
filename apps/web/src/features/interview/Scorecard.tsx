import { amount } from "@cogore/study/drill";
import { marks, roundScore, spentAt } from "@cogore/study/interview";
import { useEffect, useRef } from "react";
import type { Translate } from "../../lib/i18n";
import { Computation } from "../study/lesson/Computation";
import { DayResult } from "./Day";
import type { CaseData, Link } from "./data";
import type { Draft } from "./draft";
import { InlineHtml } from "./Html";
import { Line } from "./Line";
import { sumValue } from "./ScratchPad";
import { clockText, Replay, VoiceSwitch } from "./Stage";
import { dayHref } from "./schedule";
import type { Voice } from "./voice";

const minutes = (ms: number) => Math.round(ms / 60_000);

export function Scorecard({
  data,
  draft,
  failed,
  day,
  dayFailed,
  voice,
  onAgain,
  t,
}: {
  data: CaseData;
  draft: Draft;
  failed: boolean;
  day: number[] | null;
  dayFailed: boolean;
  voice: Voice;
  onAgain: () => void;
  t: Translate;
}) {
  const heading = useRef<HTMLHeadingElement>(null);
  useEffect(() => {
    heading.current?.focus({ preventScroll: true });
    scrollTo({ top: 0 });
  }, []);
  const next = day && !dayFailed ? data.day[day.length] : undefined;
  const score = roundScore(data.rubric, draft.marks);
  const weak = data.rubric.filter((row) => (draft.marks[row.id] ?? "weak") === "weak");
  const fixes = new Map<string, Link>(
    weak.flatMap((row) => (data.fixes[row.id] ?? []).map((link) => [link.href, link] as const)),
  );
  const spent = spentAt(draft.clock, Date.now());
  const missed = data.clarify.filter((_, index) => !draft.asked.includes(index));
  const estimates = draft.estimates.flatMap((item) => {
    const value = sumValue(item.sum);
    return value === undefined ? [] : [{ ...item, value }];
  });
  return (
    <div className="case-card">
      <h1 ref={heading} tabIndex={-1}>
        {t("interview.room.result")}
      </h1>
      <p className="study-lead">
        {t("interview.card.score", { percent: Math.round(score * 100) })}
      </p>
      {failed && <p role="alert">{t("interview.card.notSaved")}</p>}
      {dayFailed && <p role="alert">{t("interview.room.dayFailed")}</p>}
      {day && day.length === data.day.length && <DayResult day={data.day} scores={day} t={t} />}
      <div className="case-actions">
        <a className="btn btn-primary btn-lg" href={next ? dayHref(next) : "/interview"}>
          {t(next ? "interview.room.next" : "interview.room.pick")}
        </a>
        <a className="btn btn-text" href="#answer" data-open-case>
          {t("interview.card.read")}
        </a>
        <button className="btn btn-text" type="button" onClick={onAgain}>
          {t("interview.card.again")}
        </button>
      </div>
      <section aria-labelledby="card-timeline">
        <div className="room-controls">
          <h2 id="card-timeline">{t("interview.room.timeline")}</h2>
          <VoiceSwitch voice={voice} t={t} />
        </div>
        <ol className="room-timeline">
          {draft.timeline.map(({ id, line, at }) => (
            <li key={id}>
              <span className="tabular">{clockText(at - (at % 1000))}</span>
              <details className="room-details">
                <summary>
                  <Line data={data} line={line} t={t} brief />
                </summary>
                <Line data={data} line={line} t={t} />
                <Replay voice={voice} hash={data.clips[line]} t={t} />
              </details>
            </li>
          ))}
        </ol>
      </section>
      <section aria-labelledby="card-rows">
        <h2 id="card-rows">{t("interview.card.rows")}</h2>
        <ul className="case-rows">
          {data.rubric.map((row) => {
            const mark = draft.marks[row.id] ?? "weak";
            return (
              <li key={row.id}>
                <span>{row.criterion}</span>
                <span className="case-steps" data-mark={mark} aria-hidden="true">
                  {marks.map((step) => (
                    <span key={step} data-on={marks.indexOf(step) <= marks.indexOf(mark)} />
                  ))}
                </span>
                <strong>{t(`interview.level.${mark}`)}</strong>
                {mark !== "staff" && (
                  <p className="case-muted">
                    <strong>{t("interview.room.staff")}</strong> <InlineHtml html={row.staff} />
                  </p>
                )}
              </li>
            );
          })}
        </ul>
      </section>
      <section aria-labelledby="card-fix">
        <h2 id="card-fix">{t("interview.card.fix")}</h2>
        {weak.length === 0 ? (
          <p>{t("interview.room.try")}</p>
        ) : (
          <ul className="case-links">
            {[...fixes.values()].map((link) => (
              <li key={link.href}>
                <a href={link.href}>{link.title}</a>
              </li>
            ))}
          </ul>
        )}
      </section>
      <div className="case-card-more">
        <div>
          <section aria-labelledby="card-time">
            <h2 id="card-time">{t("interview.card.time")}</h2>
            <dl className="case-pairs">
              {data.plan.map((item, index) => (
                <div key={item.phase}>
                  <dt>{item.phase}</dt>
                  <dd className="tabular">
                    {t("interview.card.timeRow", {
                      used: minutes(spent[index] ?? 0),
                      planned: item.minutes,
                    })}
                  </dd>
                </div>
              ))}
            </dl>
          </section>
          <section aria-labelledby="card-asked">
            <h2 id="card-asked">
              {t("interview.card.asked", { count: draft.asked.length, total: data.clarify.length })}
            </h2>
            {missed.length > 0 && (
              <>
                <h3>{t("interview.card.missed")}</h3>
                <ul className="case-missed">
                  {missed.map((item) => (
                    <li key={item.ask}>
                      <InlineHtml html={item.ask} />
                    </li>
                  ))}
                </ul>
              </>
            )}
          </section>
        </div>
        <section aria-labelledby="card-numbers">
          <h2 id="card-numbers">{t("interview.card.numbers")}</h2>
          <h3>{t("interview.card.yours")}</h3>
          {estimates.length ? (
            <dl className="case-pairs">
              {estimates.map((item) => (
                <div key={item.id}>
                  <dt>{item.label || item.sum}</dt>
                  <dd className="tabular">{amount(item.value, "", 5)}</dd>
                </div>
              ))}
            </dl>
          ) : (
            <p className="case-muted">{t("interview.card.noNumbers")}</p>
          )}
          <h3>{t("interview.card.reference")}</h3>
          <dl className="case-pairs">
            {data.numbers.map((item) => (
              <div key={item.label}>
                <dt>
                  <InlineHtml html={item.label} />
                </dt>
                <dd className="tabular">{amount(item.value, item.unit, 4)}</dd>
                <dd className="case-calculation">
                  <Computation label={t("study.computed")} line={item.calculation} />
                </dd>
              </div>
            ))}
          </dl>
        </section>
      </div>
    </div>
  );
}
