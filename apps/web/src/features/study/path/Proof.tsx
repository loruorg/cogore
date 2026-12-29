import { mixedTest, proofLength, proofPass } from "@cogore/study";
import type { Outcome } from "@cogore/study/placement";
import { useEffect, useRef, useState } from "react";
import { feedback } from "../../../lib/feedback";
import { useMessages } from "../../../lib/i18n";
import { finishStep, loadStudy, recordAnswer, studyOwner } from "../../../state/study";
import { QuestionForm } from "../../placement/QuestionForm";
import { type QuestionView, readGraph, readQuestionFile } from "../../review/content";
import { currentPath } from "./current";

interface Props {
  course: string;
  modules: string[][];
  paths: string[];
}
type Entry = { lesson: string; question: QuestionView; title: string };
async function loadQuestions(modules: string[][]): Promise<Entry[]> {
  const wanted = new Set(modules.flat());
  const graph = await readGraph();
  const lessons = graph.lessons.filter(({ id }) => wanted.has(id));
  const tracks = new Set(lessons.map(({ track }) => track));
  const files = await Promise.all([...tracks].map(readQuestionFile));
  const bank = new Map(files.flatMap((file) => Object.entries(file)));
  const titles = new Map(lessons.map(({ id, title }) => [id, title]));
  return mixedTest(modules, bank, crypto.randomUUID()).map((entry) => ({
    ...entry,
    title: titles.get(entry.lesson) ?? "",
  }));
}

export default function Proof({ course, modules, paths }: Props) {
  const { t, locale } = useMessages();
  const [questions, setQuestions] = useState<Entry[]>();
  const [index, setIndex] = useState(0);
  const [answers, setAnswers] = useState<boolean[]>([]);
  const [busy, setBusy] = useState(false);
  const [failed, setFailed] = useState(false);
  const [retry, setRetry] = useState<() => void>();
  const owner = useRef("");
  const heading = useRef<HTMLHeadingElement>(null);
  const href = `/courses/${course}`;
  const correct = answers.filter(Boolean).length;
  const passed = correct >= proofPass;
  useEffect(() => {
    let active = true;
    owner.current = studyOwner();
    void Promise.all([loadQuestions(modules), loadStudy()])
      .then(([items]) => {
        if (active) setQuestions(items);
      })
      .catch(() => {
        if (active) setFailed(true);
      });
    return () => {
      active = false;
    };
  }, [modules]);
  useEffect(() => {
    if (index === 0) return;
    heading.current?.focus({ preventScroll: true });
    scrollTo(0, 0);
  }, [index]);
  if (failed)
    return (
      <div>
        <p role="alert">{t("courses.load")}</p>
        <button className="btn btn-primary" type="button" onClick={() => location.reload()}>
          {t("courses.again")}
        </button>
      </div>
    );
  if (!questions)
    return <p aria-busy="true">{t("courses.rules", { pass: proofPass, count: proofLength })}</p>;
  const current = questions[index];
  if (!current) {
    const missed = new Map(
      questions.flatMap(({ lesson, title }, i) => (answers[i] ? [] : [[lesson, title] as const])),
    );
    const path = currentPath();
    const back = path && paths.includes(path) ? `/paths/${path}` : undefined;
    return (
      <section className="proof-result" data-passed={passed}>
        <h2 ref={heading} tabIndex={-1}>
          {t("courses.result", { right: correct, count: proofLength })}
        </h2>
        <p>{t(passed ? "courses.passed" : "courses.retry")}</p>
        {[...missed].map(([id, title]) => (
          <a className="study-link" href={`/lessons/${id}`} key={id}>
            {title}
          </a>
        ))}
        {passed ? (
          <a className="btn btn-primary btn-lg" href={back ?? href}>
            {t(back ? "paths.back" : "courses.open")}
          </a>
        ) : (
          <button
            className="btn btn-primary btn-lg"
            type="button"
            onClick={() => location.reload()}
          >
            {t("courses.again")}
          </button>
        )}
      </section>
    );
  }
  const save = async (action: () => Promise<unknown>) => {
    if (owner.current !== studyOwner()) return location.reload();
    setBusy(true);
    setRetry(undefined);
    try {
      await action();
    } catch {
      setRetry(() => () => void save(action));
    } finally {
      setBusy(false);
    }
  };
  const answer = (outcome: Outcome) => {
    if (busy || answers.length !== index) return;
    const right = outcome === "right";
    feedback(right ? "right" : "wrong");
    setAnswers([...answers, right]);
    void save(() =>
      recordAnswer({
        lesson: current.lesson,
        question: current.question.id,
        source: "lesson",
        correct: right,
      }),
    );
  };
  const last = index === proofLength - 1;
  const advance = () => {
    if (busy || retry || answers.length !== index + 1) return;
    if (last && passed) {
      void save(async () => {
        await finishStep("proof", course);
        feedback("finish");
        setIndex(index + 1);
      });
    } else setIndex(index + 1);
  };
  return (
    <section>
      <h2 tabIndex={-1} ref={heading}>
        {t("courses.question", { at: index + 1, count: proofLength })}
      </h2>
      <p className="proof-rules">{t("courses.rules", { pass: proofPass, count: proofLength })}</p>
      <QuestionForm
        key={index}
        question={current.question}
        next={t(last ? "courses.results" : "courses.next")}
        onAnswer={answer}
        onNext={advance}
        t={t}
        busy={busy || !!retry}
        number={(value) =>
          new Intl.NumberFormat(locale, { maximumSignificantDigits: 6 }).format(value)
        }
      />
      {retry && (
        <div role="alert">
          <p>{t("courses.save")}</p>
          <button className="btn btn-secondary" type="button" onClick={retry}>
            {t("courses.again")}
          </button>
        </div>
      )}
    </section>
  );
}
