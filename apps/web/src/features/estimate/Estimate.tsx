import { amount } from "@cogore/study/drill";
import {
  nextEstimate,
  outcome,
  playDay,
  questionOfDay,
  shiftDay,
  utcDay,
} from "@cogore/study/estimate";
import { type ReactNode, useEffect, useMemo, useRef, useState } from "react";
import { msUntilNextDaily } from "../../lib/daily-number";
import { feedback } from "../../lib/feedback";
import { useMessages } from "../../lib/i18n";
import { Calculator, type Pad } from "./Calculator";
import { DateLinks, Days } from "./Days";
import { type History, readWeek, saveTry } from "./history";
import { Attempts, Result } from "./Result";

interface Props {
  initialDay: string;
  lessons: Record<string, string>;
  children: ReactNode;
}

export default function Estimate({ initialDay, lessons, children }: Props) {
  const { t } = useMessages();
  const [dates, setDates] = useState({ day: initialDay, today: initialDay });
  const { day, today } = dates;
  const [history, setHistory] = useState<History>(new Map());
  const [busy, setBusy] = useState(true);
  const [error, setError] = useState<string>();
  const calculator = useRef<Pad>(null);
  const submitted = useRef(false);
  const daily = useMemo(() => questionOfDay(day), [day]);
  const [round, setRound] = useState<{ question: typeof daily; guesses: number[] }>();
  const question = round?.question ?? daily;
  const guesses = round?.guesses ?? history.get(day) ?? [];
  const done = outcome(guesses, question.answer) !== "open";

  const next = useMemo(() => (done ? nextEstimate(question) : undefined), [done, question]);
  function changeRound(question?: typeof daily) {
    feedback("tap");
    submitted.current = false;
    setError(undefined);
    setRound(question ? { question, guesses: [] } : undefined);
    document
      .getElementById("est-question")
      ?.scrollIntoView({ block: "start", behavior: "instant" });
  }
  useEffect(() => {
    let version = 0;
    let timer: number;
    const load = () => {
      const id = ++version;
      clearTimeout(timer);
      timer = window.setTimeout(load, msUntilNextDaily() + 10);
      const today = utcDay(Date.now());
      const day = playDay(new URLSearchParams(location.search).get("day"), today);
      const end = day < shiftDay(today, -6) ? day : today;
      setBusy(true);
      setDates({ day, today });
      readWeek(end)
        .then((week) => {
          if (id !== version) return;
          setHistory(week);
          setBusy(false);
          setError(undefined);
        })
        .catch(() => {
          if (id === version) setError(t("estimate.loadError"));
        });
    };
    const resume = () => {
      if (!document.hidden) load();
    };
    load();
    document.addEventListener("visibilitychange", resume);
    window.addEventListener("pageshow", resume);
    return () => {
      ++version;
      clearTimeout(timer);
      document.removeEventListener("visibilitychange", resume);
      window.removeEventListener("pageshow", resume);
    };
  }, [t]);

  const guess = async (value: number) => {
    if (busy || done) return;
    setError(undefined);
    submitted.current = true;
    const result = outcome([...guesses, value], question.answer);
    feedback(result === "bullseye" ? "perfect" : result === "hit" ? "right" : "wrong");
    if (round) {
      setRound({ ...round, guesses: [...guesses, value] });
      return;
    }
    setBusy(true);
    try {
      const next = await saveTry(day, guesses.length, value);
      setHistory((previous) => new Map(previous).set(day, next));
    } catch {
      setError(t("estimate.saveError"));
    } finally {
      setBusy(false);
    }
  };
  return (
    <>
      <header className="est-head">
        <h1>{t("nav.estimate")}</h1>
        {children}
        {round ? (
          <button type="button" className="btn btn-text" onClick={() => changeRound()}>
            {t("estimate.original")}
          </button>
        ) : (
          <DateLinks day={day} today={today} t={t} />
        )}
      </header>
      <div className="est-layout" data-done={done}>
        <div className="est-problem">
          <h2 id="est-question">{question.prompt}</h2>
          {round && <p className="est-rules">{t("estimate.repeat")}</p>}
          <ul className="est-inputs">
            {question.given.map(({ label, value, unit }) => {
              const number = amount(value, unit, 6);
              const content = (
                <>
                  <span>{label}</span>
                  <strong className="mono">{number}</strong>
                </>
              );
              return (
                <li key={label}>
                  {done ? (
                    <div>{content}</div>
                  ) : (
                    <button
                      type="button"
                      disabled={busy}
                      title={t("estimate.insert", { value: number })}
                      onClick={() => calculator.current?.insert(unit === "%" ? value / 100 : value)}
                    >
                      {content}
                    </button>
                  )}
                </li>
              );
            })}
          </ul>
          {!done && !guesses.length && <p className="est-rules">{t("estimate.rules")}</p>}
          <Attempts question={question} guesses={guesses} t={t} />
          {error && <p role="alert">{error}</p>}
        </div>
        {done ? (
          <Result
            key={question.seed}
            vary={next ? () => changeRound(next) : undefined}
            variant={!!round}
            question={question}
            day={day}
            practice={day !== today}
            guesses={guesses}
            t={t}
            lesson={lessons[question.lesson] ?? t("estimate.lesson")}
            focus={submitted.current}
          />
        ) : (
          <Calculator
            key={`${day}-${question.seed}-${guesses.length}`}
            ref={calculator}
            unit={question.unit}
            count={guesses.length}
            busy={busy}
            onGuess={guess}
            t={t}
          />
        )}
        <Days day={day} history={history} t={t} />
      </div>
    </>
  );
}
