import { type Mark, marks } from "@cogore/study/interview";
import { useEffect, useRef, useState } from "react";
import type { Translate } from "../../lib/i18n";
import type { CaseData } from "./data";
import { Html, InlineHtml } from "./Html";
import { type Recorder, Recording } from "./Recorder";
import { Replay, Stage } from "./Stage";
import type { Voice } from "./voice";

export function Score({
  data,
  given,
  recorder,
  voice,
  onMark,
  onDone,
  onBack,
  t,
}: {
  data: CaseData;
  given: Record<string, Mark>;
  recorder: Recorder;
  voice: Voice;
  onMark: (row: string, mark: Mark) => void;
  onDone: () => void;
  onBack: () => void;
  t: Translate;
}) {
  const heading = useRef<HTMLHeadingElement>(null);
  const [index, setIndex] = useState(() =>
    Math.max(
      0,
      data.rubric.findIndex((item) => !given[item.id]),
    ),
  );
  const row = data.rubric[index];
  const last = index === data.rubric.length - 1;
  useEffect(() => {
    if (!row) return;
    heading.current?.focus({ preventScroll: true });
    scrollTo({ top: 0 });
  }, [row]);
  if (!row) return null;
  return (
    <form
      className="case-scoring"
      onSubmit={(event) => {
        event.preventDefault();
        if (!given[row.id]) return;
        voice.stop();
        if (!last) setIndex(index + 1);
        else onDone();
      }}
    >
      <h1 ref={heading} tabIndex={-1}>
        {t("interview.score.title")}
      </h1>
      {index === 0 && (
        <>
          <Stage voice={voice} kind={data.kind} t={t} hash={data.clips.close}>
            {t("interview.say.close")}
          </Stage>
          <details className="room-details">
            <summary>{t("interview.room.answers")}</summary>
            <h2>{t("interview.room.opening")}</h2>
            <Html html={data.example} />
            <Replay voice={voice} hash={data.clips.example} t={t} example />
            {Object.keys(recorder.takes).map((id) => {
              const n = Number(id.match(/\d+$/u)?.[0]);
              const turn = id.startsWith("turn") ? data.turns[n] : undefined;
              return (
                <section key={id}>
                  <h3>{turn ? <InlineHtml html={turn.ask} /> : data.plan[n]?.phase}</h3>
                  <Recording recorder={recorder} voice={voice} id={id} t={t} readOnly />
                  {turn && (
                    <>
                      <Html html={turn.answer} />
                      <Replay voice={voice} hash={data.clips[`answer${n}`]} t={t} example />
                    </>
                  )}
                </section>
              );
            })}
            <p className="case-muted">{t("interview.room.private")}</p>
          </details>
        </>
      )}
      <p className="case-muted">
        {t("interview.room.scoring", { number: index + 1, total: data.rubric.length })}
      </p>
      <fieldset key={row.id}>
        <legend>{row.criterion}</legend>
        <p>{t("interview.score.lead")}</p>
        <div className="case-marks">
          {marks.map((mark) => (
            <label key={mark}>
              <input
                type="radio"
                name={row.id}
                value={mark}
                required
                checked={given[row.id] === mark}
                onChange={() => onMark(row.id, mark)}
              />
              <span>
                <strong>{t(`interview.level.${mark}`)}</strong>
                <InlineHtml html={row[mark]} />
              </span>
            </label>
          ))}
        </div>
      </fieldset>
      <div className="case-actions">
        <button className="btn btn-primary btn-lg" type="submit" disabled={!given[row.id]}>
          {t(last ? "interview.room.done" : "interview.room.step")}
        </button>
        <button
          className="btn btn-text"
          type="button"
          onClick={() => (index ? setIndex(index - 1) : onBack())}
        >
          {t(index ? "interview.room.back" : "interview.score.back")}
        </button>
      </div>
    </form>
  );
}
