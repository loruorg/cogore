import { amount, type Draw } from "@cogore/study/drill";
import type { Outcome } from "@cogore/study/placement";
import type { OwnCard } from "@cogore/study/review";
import {
  type Card,
  type Given,
  grade,
  type Key,
  keyOf,
  type QuestionView,
  shuffle,
} from "@cogore/study/session";
import { type FormEvent, useEffect, useId, useRef, useState } from "react";
import { Icon } from "../../components/Icon";
import { feedback } from "../../lib/feedback";
import type { Translate } from "../../lib/i18n";
import { Html } from "../interview/Html";
import { Companion } from "../practice/Companion";
import { AnswerMeter, Plot } from "../practice/Figures";
import "../practice/figures.css";
import { Pairs, Slider } from "../practice/inputs";
import { Back, Front } from "../review/CardFace";
import { Computation } from "../study/lesson/Computation";
import "./question.css";

export type Exercise =
  | (QuestionView & { estimate?: boolean; draw?: Draw })
  | { id: string; kind: "gap"; prompt: string; why: string; answer: string }
  | { id: string; kind: "recall"; prompt: string; why: string; own?: OwnCard }
  | { id: string; kind: "match"; pairs: Card[] };

const instructions = {
  choice: "practice.choose",
  multi: "practice.multi",
  order: "practice.order",
  match: "practice.pair",
  recall: "practice.recall",
  gap: "practice.gap",
  number: "practice.number",
  estimate: "practice.estimate",
  trace: "practice.readTrace",
  curve: "practice.readCurve",
  share: "practice.fillScale",
  blocks: "practice.fillScale",
} as const;

interface Props {
  question: Exercise;
  next: string;
  onAnswer(outcome: Outcome): void;
  onNext(): void;
  t: Translate;
  number(value: number): string;
  mode?: "lesson" | "practice" | "placement";
  busy?: boolean;
  combo?: number;
  retrying?: boolean;
}

function answerKey(q: Exercise): Key {
  if (q.kind === "match") {
    const mixed = shuffle(q.pairs.length, q.id);
    return { kind: "match", order: q.pairs.map((_, index) => mixed.indexOf(index)) };
  }
  return q.kind === "gap" || q.kind === "recall" ? q : keyOf(q);
}

/** A shortcut only acts on the visible exercise. Other controls keep their native keys. */
function keys(event: KeyboardEvent, form: HTMLFormElement, lesson: boolean) {
  if (event.ctrlKey || event.metaKey || event.altKey || event.isComposing || event.defaultPrevented)
    return;
  const target = event.target;
  if (
    !(target instanceof HTMLElement) ||
    target.closest("textarea,select,dialog,[contenteditable=true]")
  )
    return;
  if (target.closest("summary") || (!form.contains(target) && target.closest("input,a,button")))
    return;
  const box = form.getBoundingClientRect();
  if (lesson && (box.top > innerHeight * 0.65 || box.bottom < innerHeight * 0.25)) return;
  if (/^[0-9.,+-]$/u.test(event.key) && !target.closest("button,input")) {
    const input = form.querySelector<HTMLInputElement>("input[type=text]:not([readonly])");
    if (input && form.dataset.kind !== "gap") {
      input.focus({ preventScroll: true });
      input.scrollIntoView({ block: "nearest" });
      return;
    }
  }
  if (event.key === "Enter") {
    if (target.closest("button")) return;
    event.preventDefault();
    if (!event.repeat) form.requestSubmit();
    return;
  }
  if (!/^[1-9]$/u.test(event.key) || target.matches("input[type=text],input[type=range]")) return;
  const control = form.querySelector<HTMLElement>(`[data-option="${Number(event.key) - 1}"]`);
  if (!control) return;
  event.preventDefault();
  if (!event.repeat) {
    form.focus({ preventScroll: true });
    control.click();
    control.scrollIntoView({ block: "nearest" });
  }
}

export function QuestionForm({
  question: q,
  next,
  onAnswer,
  onNext,
  t,
  number,
  mode = "placement",
  busy = false,
  combo = 0,
  retrying = false,
}: Props) {
  const id = useId();
  const own = q.kind === "recall" && q.own ? { kind: "own" as const, card: q.own } : undefined;
  const [picked, setPicked] = useState<number[]>([]);
  const [typed, setTyped] = useState("");
  const [problem, setProblem] = useState("");
  const [outcome, setOutcome] = useState<Outcome>();
  const [turned, setTurned] = useState(false);
  const [close, setClose] = useState(false);
  const form = useRef<HTMLFormElement>(null);
  const reply = useRef<HTMLParagraphElement>(null);
  const reveal = useRef<HTMLDivElement>(null);
  const key = answerKey(q);
  const done = !!outcome;
  const order = q.kind === "order";
  const options = order
    ? done
      ? q.items
      : shuffle(q.items.length, q.id).map((i) => q.items[i] ?? "")
    : q.kind === "choice" || q.kind === "multi"
      ? q.choices
      : [];
  const pick = (index: number) => {
    feedback("pick");
    setProblem("");
    setPicked(
      q.kind === "choice"
        ? [index]
        : picked.includes(index)
          ? picked.filter((i) => i !== index)
          : [...picked, index],
    );
  };
  const settle = (value: Outcome) => {
    setProblem("");
    setOutcome(value);
    onAnswer(value);
  };
  const ask = (text: string) => {
    feedback("deny");
    setProblem(text);
  };
  const check = (given: Given) => {
    const verdict = grade(key, given);
    if (verdict === "unread") {
      ask(t(q.kind === "gap" ? "practice.gapFirst" : "placement.numberFirst"));
      form.current?.querySelector<HTMLInputElement>("input[type=text]")?.focus();
      return;
    }
    setClose(verdict === "close");
    settle(verdict === "right" ? "right" : "wrong");
  };
  const submit = (event: FormEvent) => {
    event.preventDefault();
    if (busy) return;
    if (done) return onNext();
    if (q.kind === "recall") {
      if (turned) return ask(t("practice.rate"));
      feedback("flip");
      setTurned(true);
      return;
    }
    if (q.kind === "match" && (picked.length !== q.pairs.length || picked.includes(-1)))
      return ask(t("practice.pairAll"));
    if (options.length && picked.length < (order ? options.length : 1))
      return ask(t(order ? "placement.orderAll" : "placement.pickFirst"));
    check(q.kind === "number" || q.kind === "gap" ? typed : picked);
  };
  useEffect(() => {
    const press = (e: KeyboardEvent) => {
      if (form.current) keys(e, form.current, mode === "lesson");
    };
    addEventListener("keydown", press);
    return () => removeEventListener("keydown", press);
  }, [mode]);
  useEffect(() => {
    const el = done ? reply.current : turned ? reveal.current : null;
    if (!el) return;
    el.focus({ preventScroll: true });
    (el.closest(".question-bottom") ?? el).scrollIntoView({ block: "nearest" });
  }, [done, turned]);
  const change = (value: string) => {
    setTyped(value);
    setProblem("");
  };
  const mark = (index: number): "right" | "wrong" | "rest" | undefined => {
    if (!done) return;
    if (key.kind === "order") return key.order[index] === picked[index] ? "right" : "rest";
    if (key.kind === "choice")
      return key.answers.includes(index) ? "right" : picked.includes(index) ? "wrong" : "rest";
  };
  const right = outcome === "right";
  const estimate = q.kind === "number" && q.estimate && !q.figure;
  const plot = q.kind === "choice" && q.figure;
  const meter = q.kind === "number" && q.figure;
  const figure = plot || meter;
  const task = instructions[figure ? figure.kind : estimate ? "estimate" : q.kind];
  const rate = q.kind === "recall" && turned && !done;
  return (
    <form
      className="question"
      ref={form}
      tabIndex={-1}
      onSubmit={submit}
      noValidate
      data-done={done}
      data-question={q.id}
      data-kind={estimate ? "estimate" : q.kind}
    >
      <div className="question-body">
        <div id={id} className="question-prompt">
          {q.kind === "match" ? (
            t("practice.match")
          ) : q.kind === "number" && q.draw ? (
            <>
              <p>{q.draw.prompt}</p>
              <dl className="practice-given">
                {q.draw.given.map((item) => (
                  <div key={item.label}>
                    <dt>{item.label}</dt>
                    <dd>{amount(item.value, item.unit, 6)}</dd>
                  </div>
                ))}
              </dl>
            </>
          ) : own ? (
            <Front face={own} t={t} />
          ) : (
            <Html html={q.prompt} />
          )}
        </div>
        <p className="question-help" id={`${id}-help`}>
          {t(done && order ? "practice.correctOrder" : task)}
          {q.kind === "number" && q.tolerance > 0 && (
            <> {t("practice.tolerance", { percent: number(q.tolerance * 100) })}</>
          )}
        </p>
        {!!options.length && (
          <fieldset
            className="question-options"
            aria-labelledby={id}
            aria-describedby={done ? undefined : `${id}-help`}
          >
            {plot ? (
              <Plot
                kind={plot.kind}
                choices={options}
                pick={pick}
                picked={picked[0]}
                mark={mark}
                done={done}
                t={t}
              />
            ) : (
              options.map((option, index) => {
                const at = picked.indexOf(index);
                const state = mark(index);
                return (
                  <button
                    type="button"
                    key={option}
                    className="question-option"
                    data-option={index}
                    aria-keyshortcuts={String(index + 1)}
                    aria-pressed={done && order ? undefined : at >= 0}
                    data-mark={state}
                    disabled={done}
                    onClick={() => pick(index)}
                  >
                    <span className="question-place">{index + 1}</span>
                    <Html html={option} />
                    {state === "right" && <Icon name="pass" label={t("placement.isRight")} />}
                    {state === "wrong" && <Icon name="fail" label={t("placement.isWrong")} />}
                  </button>
                );
              })
            )}
          </fieldset>
        )}
        {order && (
          <div className="question-sequence" aria-live="polite" aria-atomic="true">
            <span>{t("practice.sequence")}</span>
            {options.map((item, index) => {
              const choice = picked[index];
              return (
                <span key={item} data-filled={choice !== undefined}>
                  {choice === undefined ? "" : choice + 1}
                </span>
              );
            })}
          </div>
        )}
        {q.kind === "match" && (
          <Pairs
            pairs={q.pairs}
            seed={q.id}
            picked={picked}
            pick={(values) => {
              setPicked(values);
              setProblem("");
            }}
            done={done}
            t={t}
          />
        )}
        {(q.kind === "number" || q.kind === "gap") && (
          <>
            {meter && q.kind === "number" && (!done || mode === "lesson") && (
              <div inert={done}>
                <AnswerMeter
                  figure={meter}
                  unit={q.unit}
                  typed={typed}
                  change={change}
                  labelledBy={id}
                  t={t}
                />
              </div>
            )}
            {estimate && q.kind === "number" && !done && (
              <Slider {...q} typed={typed} change={change} t={t} />
            )}
            <label className="question-number">
              <input
                type="text"
                inputMode={meter ? "decimal" : "text"}
                autoComplete="off"
                autoCapitalize="off"
                spellCheck={false}
                enterKeyHint="done"
                aria-labelledby={`${id} ${id}-unit`}
                aria-invalid={!!problem}
                aria-describedby={problem ? `${id}-problem` : undefined}
                value={typed}
                readOnly={done}
                onChange={(event) => change(event.target.value)}
              />
              <span id={`${id}-unit`}>{q.kind === "number" ? q.unit : ""}</span>
            </label>
          </>
        )}
        {rate && (
          <div className="practice-turned" ref={reveal} tabIndex={-1}>
            {own ? <Back face={own} t={t} number={number} /> : <Html html={q.why} />}
            <p>{t("practice.remember")}</p>
          </div>
        )}
      </div>
      <div className="question-bottom">
        {problem && (
          <p className="question-problem" id={`${id}-problem`} role="alert">
            {problem}
          </p>
        )}
        {done && (
          <div className={mode === "lesson" ? "question-reply quiz-why" : "question-reply"}>
            <p
              role="status"
              className="question-verdict"
              data-outcome={outcome}
              ref={reply}
              tabIndex={-1}
            >
              <Icon name={right ? "pass" : outcome === "unsure" ? "hint" : "fail"} />
              {right && retrying
                ? t("practice.recovered")
                : mode === "lesson"
                  ? t(right ? "lessons.right" : close ? "lessons.close" : "lessons.wrong")
                  : t(
                      right
                        ? "placement.right"
                        : close
                          ? "lessons.close"
                          : outcome === "unsure"
                            ? "placement.unsureReply"
                            : mode === "practice"
                              ? "practice.later"
                              : "practice.why",
                    )}
              {right && combo > 1 && (
                <span className="game-part practice-combo">
                  {t("practice.row", { count: combo })}
                </span>
              )}
              {mode === "practice" && (
                <Companion state={right ? (combo > 1 || retrying ? "combo" : "right") : "wrong"} />
              )}
            </p>
            <div>
              {q.kind === "number" && (
                <p className="question-answer">
                  {t("placement.answerIs", {
                    answer: q.draw
                      ? amount(q.answer, q.unit, Number.isInteger(q.answer) ? 6 : 3)
                      : `${q.answer} ${q.unit}`.trim(),
                  })}
                </p>
              )}
              {q.kind === "match" ? (
                <div className="correct-pairs">
                  {q.pairs.map((c) => (
                    <div key={c.key}>
                      <Html html={c.front} />
                      <Html html={c.back} />
                    </div>
                  ))}
                </div>
              ) : q.kind === "number" && q.draw ? (
                <>
                  <ol className="question-why">
                    {q.draw.steps.map((s) => (
                      <li key={s}>{s}</li>
                    ))}
                  </ol>
                  {right && q.draw.anchor && (
                    <details className="practice-reason">
                      <summary>{t("practice.mental")}</summary>
                      <p>{q.draw.anchor}</p>
                    </details>
                  )}
                </>
              ) : own ? (
                <Back face={own} t={t} number={number} />
              ) : (
                <Html className="question-why" html={q.why} />
              )}
              {q.kind === "number" && q.calculation && (
                <Computation label={t("study.computed")} line={q.calculation} />
              )}
            </div>
          </div>
        )}
        <div className="question-actions">
          {rate ? (
            <>
              <button
                type="button"
                className="btn btn-secondary"
                aria-keyshortcuts="1"
                data-option={0}
                onClick={() => check("again")}
              >
                <span aria-hidden="true">1</span> {t("practice.again")}
              </button>
              <button
                type="button"
                className="btn btn-primary"
                aria-keyshortcuts="2"
                data-option={1}
                onClick={() => check("good")}
              >
                <span aria-hidden="true">2</span> {t("practice.good")}
              </button>
            </>
          ) : (
            <>
              <button
                className={
                  mode === "lesson" ? "btn btn-primary btn-lg quiz-check" : "btn btn-primary btn-lg"
                }
                type="submit"
                disabled={busy}
              >
                {done
                  ? next
                  : t(
                      q.kind === "recall"
                        ? "review.show"
                        : mode === "practice"
                          ? "practice.check"
                          : "placement.check",
                    )}
              </button>
              {!done && mode === "placement" && (
                <button className="btn btn-text" type="button" onClick={() => settle("unsure")}>
                  {t("placement.unsure")}
                </button>
              )}
            </>
          )}
        </div>
      </div>
    </form>
  );
}
