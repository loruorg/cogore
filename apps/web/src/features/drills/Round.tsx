import { amount, type Draw, drillById, gradeAnswer, num, readAnswer } from "@cogore/study/drill";
import { type FormEvent, useEffect, useId, useMemo, useRef, useState } from "react";
import { Icon } from "../../components/Icon";
import { feedback } from "../../lib/feedback";
import type { Translate } from "../../lib/i18n";
import { keepRound, readRound } from "../practice/round";
import { Clock } from "./Clock";
import { ReviewButton } from "./ReviewButton";
import { type LessonLink, Solution } from "./Solution";
import type { Question } from "./sets";

export type Outcome = "right" | "second" | "close" | "wrong" | "shown";
export interface Result {
  question: Question;
  outcome: Outcome;
  ms: number;
}
type Saved = { id: string; seed: number; result?: Pick<Result, "outcome" | "ms"> };
export function resumeDrills() {
  const saved = readRound<Saved[]>("drills");
  if (!Array.isArray(saved) || !saved.length) return;
  const questions: Question[] = [];
  const results: Result[] = [];
  for (const row of saved) {
    const drill = drillById(row?.id);
    if (!drill || !Number.isInteger(row.seed)) return;
    const question = { drill, seed: row.seed };
    questions.push(question);
    if (row.result) results.push({ ...row.result, question });
  }
  return { questions, results };
}
type Miss = { kind: "close" | "wrong" | "sign"; factor: number };

function missOf(value: number, draw: Draw): Miss {
  if (value === 0 || Math.sign(value) !== Math.sign(draw.answer))
    return { kind: "sign", factor: 0 };
  const kind = gradeAnswer(value, draw) === "close" ? "close" : "wrong";
  return { kind, factor: value / draw.answer };
}
const times = (factor: number) => num(factor < 1 ? 1 / factor : factor, 2);

/** One question. `onDone` runs once, when the answer is right or the steps are open. */
function Ask({
  question,
  lessons,
  last,
  onDone,
  onNext,
  onAgain,
  t,
}: {
  question: Question;
  lessons: readonly LessonLink[];
  last: boolean;
  onDone: (outcome: Outcome, ms: number) => void;
  onNext: () => void;
  onAgain: () => void;
  t: Translate;
}) {
  const id = useId();
  const draw = useMemo(() => question.drill.generate(question.seed), [question]);
  const [since] = useState(() => Date.now());
  const [text, setText] = useState("");
  const [attempted, setAttempted] = useState(false);
  const [miss, setMiss] = useState<Miss | null>(null);
  const [unreadable, setUnreadable] = useState(false);
  const [done, setDone] = useState<{ outcome: Outcome; ms: number } | null>(null);
  const field = useRef<HTMLInputElement>(null);
  const next = useRef<HTMLButtonElement>(null);
  const value = readAnswer(text, draw.unit);

  // On a phone the keyboard would cover the numbers, so only a mouse device gets the focus.
  useEffect(() => {
    if (matchMedia("(pointer: fine)").matches) field.current?.focus({ preventScroll: true });
  }, []);
  useEffect(() => {
    if (done) {
      next.current?.focus({ preventScroll: true });
      next.current
        ?.closest("form")
        ?.querySelector(".drill-verdict")
        ?.scrollIntoView({ block: "nearest" });
    }
  }, [done]);
  useEffect(() => {
    if (miss)
      field.current?.form?.querySelector(".drill-verdict")?.scrollIntoView({ block: "nearest" });
  }, [miss]);

  const end = (outcome: Outcome) => {
    const ms = Date.now() - since;
    setDone({ outcome, ms });
    onDone(outcome, ms);
  };
  const check = (event: FormEvent) => {
    event.preventDefault();
    if (done) return onNext();
    setUnreadable(value === undefined);
    if (value === undefined) {
      feedback("deny");
      field.current?.focus();
      return;
    }
    if (gradeAnswer(value, draw) === "right") end(attempted ? "second" : "right");
    else {
      const next = missOf(value, draw);
      feedback(next.kind === "close" ? "near" : "wrong");
      setAttempted(true);
      setMiss(next);
      field.current?.select();
    }
  };
  const giveUp = () => end(miss?.kind === "close" ? "close" : attempted ? "wrong" : "shown");
  const right = done?.outcome === "right" || done?.outcome === "second";
  const answer = amount(draw.answer, draw.unit);

  return (
    <div className="drill-ask">
      <div className="drill-problem">
        <h2 id={`${id}-title`}>{question.drill.title}</h2>
        <p className="drill-prompt">{draw.prompt}</p>
        <dl className="drill-given">
          {draw.given.map((item) => (
            <div key={item.label}>
              <dt>{item.label}</dt>
              <dd>{amount(item.value, item.unit, 6)}</dd>
            </div>
          ))}
        </dl>
      </div>
      <div className="drill-work">
        <form onSubmit={check} aria-labelledby={`${id}-title`} noValidate>
          <label htmlFor={`${id}-answer`}>
            {draw.unit ? t("drills.answerIn", { unit: draw.unit }) : t("drills.answer")}
          </label>
          <input
            id={`${id}-answer`}
            ref={field}
            className="drill-field"
            type="text"
            autoComplete="off"
            autoCapitalize="off"
            autoCorrect="off"
            spellCheck={false}
            enterKeyHint="done"
            readOnly={done !== null}
            value={text}
            aria-invalid={unreadable || undefined}
            aria-describedby={`${id}-read`}
            onChange={(event) => {
              setText(event.target.value);
              setMiss(null);
              setUnreadable(false);
            }}
          />
          <p id={`${id}-read`} className="drill-read" data-bad={unreadable || undefined}>
            {unreadable
              ? t("drills.answer.unreadable")
              : value === undefined
                ? t("drills.answer.hint")
                : t("drills.answer.read", { value: amount(value, draw.unit, 4) })}
          </p>
          <div role="status" className="drill-verdict">
            {done ? (
              <p data-state={right ? "ok" : "shown"}>
                {right && <Icon name="pass" />}
                <strong>{right ? t("drills.right") : t("drills.shown", { answer })}</strong>
                {right && <span>{t("drills.right.exact", { answer })}</span>}
              </p>
            ) : (
              miss && (
                <p key={text} data-state={miss.kind === "close" ? "warn" : "hot"}>
                  <Icon name={miss.kind === "close" ? "minus" : "fail"} />
                  <strong>
                    {t(
                      miss.kind === "sign"
                        ? "drills.sign"
                        : miss.kind === "close"
                          ? "drills.close"
                          : "drills.wrong",
                    )}
                  </strong>
                  <span>
                    {miss.kind === "sign"
                      ? t(value === 0 ? "practice.nonzero" : "practice.sign")
                      : t(miss.factor > 1 ? "drills.high" : "drills.low", {
                          factor: times(miss.factor),
                        })}
                  </span>
                </p>
              )
            )}
          </div>
          <div className="drill-actions">
            {done ? (
              <>
                <button
                  ref={next}
                  className="btn btn-primary btn-lg"
                  type="button"
                  onClick={onNext}
                >
                  {last ? t("drills.finish") : t("drills.next")}
                </button>
                <button className="btn btn-text" type="button" onClick={onAgain}>
                  {t("drills.again")}
                </button>
                <ReviewButton ids={[question.drill.id]} t={t} />
              </>
            ) : (
              <>
                <button className="btn btn-primary btn-lg" type="submit">
                  {t("drills.check")}
                </button>
                <button className="btn btn-text" type="button" onClick={giveUp}>
                  {t("drills.showSteps")}
                </button>
              </>
            )}
          </div>
        </form>
        <Clock since={since} stopped={done?.ms} t={t} />
      </div>
      {done && <Solution draw={draw} lessons={lessons} t={t} />}
    </div>
  );
}

export function Round({
  questions,
  previous,
  lessonsOf,
  onAnswer,
  onEnd,
  t,
}: {
  questions: readonly Question[];
  previous: Result[];
  lessonsOf: (question: Question) => readonly LessonLink[];
  onAnswer: (result: Result) => void;
  onEnd: (results: Result[]) => void;
  t: Translate;
}) {
  const [asked, setAsked] = useState(questions);
  const [index, setIndex] = useState(previous.length);
  const [results, setResults] = useState<Result[]>(previous);
  const top = useRef<HTMLDivElement>(null);
  useEffect(() => {
    keepRound(
      "drills",
      asked.map(({ drill, seed }, i): Saved => {
        const done = results[i];
        return {
          id: drill.id,
          seed,
          ...(done && { result: { outcome: done.outcome, ms: done.ms } }),
        };
      }),
    );
  }, [asked, results]);
  // The setup form is taller than a phone screen, so the round starts at its own top.
  useEffect(() => {
    top.current?.scrollIntoView();
  }, []);
  const question = asked[index];
  if (!question) return null;
  const last = index === asked.length - 1;
  const show = () => requestAnimationFrame(() => top.current?.scrollIntoView());
  return (
    <div className="drill-round" ref={top}>
      <div className="drill-bar">
        <p className="tabular" aria-live="polite">
          {t("drills.position", { number: index + 1, total: asked.length })}
        </p>
        <button className="btn btn-text" type="button" onClick={() => onEnd(results)}>
          {t("drills.end")}
        </button>
      </div>
      <Ask
        key={`${index}-${question.seed}`}
        question={question}
        lessons={lessonsOf(question)}
        last={last}
        t={t}
        onDone={(outcome, ms) => {
          const result = { question, outcome, ms };
          const missed = results.findLastIndex((item) => item.outcome !== "right");
          if (outcome === "right") feedback("right", { combo: results.length - missed });
          else feedback(outcome === "second" ? "right" : "open");
          setResults((all) => [...all, result]);
          onAnswer(result);
        }}
        onNext={() => {
          if (last) {
            feedback(results.every((item) => item.outcome === "right") ? "perfect" : "finish");
            return onEnd(results);
          }
          setIndex(index + 1);
          show();
        }}
        onAgain={() => {
          // The same drill with new numbers comes next, and the round gets one longer.
          const seed = Math.floor(Math.random() * 2 ** 31);
          setAsked([
            ...asked.slice(0, index + 1),
            { drill: question.drill, seed },
            ...asked.slice(index + 1),
          ]);
          setIndex(index + 1);
          show();
        }}
      />
    </div>
  );
}
