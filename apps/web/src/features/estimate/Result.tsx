import { amount } from "@cogore/study/drill";
import { outcome, type Question } from "@cogore/study/estimate";
import { useEffect, useRef, useState } from "react";
import { Icon } from "../../components/Icon";
import { copyText } from "../../lib/clipboard";
import type { Translate } from "../../lib/i18n";
import { hint, shareText } from "./hints";

interface Props {
  question: Question;
  guesses: readonly number[];
  t: Translate;
}

export function Attempts({ question, guesses, t }: Props) {
  return (
    <ol
      className="est-attempts"
      aria-label={t("estimate.attempts")}
      aria-live="polite"
      aria-relevant="additions"
    >
      {guesses.map((guess, index) => {
        const { good, label, detail } = hint(guess, question.answer, t);
        return (
          <li key={guesses.slice(0, index + 1).join(",")} data-good={good}>
            <span className="mono">{amount(guess, question.unit, 5)}</span>
            <strong>
              <Icon name={good ? "pass" : "fail"} />
              {label}
            </strong>
            <span>{detail}</span>
          </li>
        );
      })}
    </ol>
  );
}

function Share({ text, t }: { text: string; t: Translate }) {
  const [state, setState] = useState<"ready" | "copied" | "manual">("ready");
  const share = async () => {
    if (navigator.share) {
      try {
        await navigator.share({ text });
        return;
      } catch (error) {
        if (error instanceof Error && error.name === "AbortError") return;
      }
    }
    try {
      await copyText(text);
      setState("copied");
    } catch {
      setState("manual");
    }
  };
  return (
    <div>
      <button type="button" className="btn btn-secondary btn-lg" onClick={share}>
        <Icon name="share" />
        {t("estimate.share")}
      </button>
      <div role="status">
        {state === "copied" && <p>{t("estimate.shared")}</p>}
        {state === "manual" && (
          <label>
            {t("estimate.copy")}
            <textarea
              rows={4}
              readOnly
              value={text}
              onFocus={(event) => event.currentTarget.select()}
            />
          </label>
        )}
      </div>
    </div>
  );
}

export function Result({
  question,
  guesses,
  t,
  day,
  practice,
  lesson,
  focus,
  vary,
  variant,
}: Props & {
  day: string;
  practice: boolean;
  lesson: string;
  focus: boolean;
  vary?: () => void;
  variant: boolean;
}) {
  const heading = useRef<HTMLHeadingElement>(null);
  const result = outcome(guesses, question.answer);
  useEffect(() => {
    if (focus) {
      heading.current?.focus({ preventScroll: true });
      heading.current?.scrollIntoView({ block: "nearest" });
    }
  }, [focus]);
  if (result === "open") return null;
  return (
    <section className="est-solution">
      <h2 ref={heading} tabIndex={-1} data-good={result !== "miss"}>
        <Icon name={result === "miss" ? "fail" : "pass"} />
        {t(`estimate.${result}`)}
        <span className="mono">{amount(question.answer, question.unit, 5)}</span>
      </h2>
      <p>{question.why}</p>
      <div className="est-replay">
        {vary && (
          <button className="btn btn-primary btn-lg" type="button" onClick={vary}>
            {t("estimate.moreNumbers")}
          </button>
        )}
        {!variant && <Share text={shareText(day, practice, guesses, question.answer, t)} t={t} />}
      </div>
      <h3>{t("estimate.steps")}</h3>
      <ol>
        {question.steps.map((step) => (
          <li key={step}>{step}</li>
        ))}
      </ol>
      <h3>{t("estimate.assumption")}</h3>
      <p>{question.assumption}</p>
      <a className="est-lesson" href={`/lessons/${question.lesson}`}>
        {t("estimate.lesson")} · {lesson}
        <Icon name="forward" />
      </a>
    </section>
  );
}
