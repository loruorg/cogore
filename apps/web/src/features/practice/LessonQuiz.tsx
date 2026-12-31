import { keyOf, type QuestionView } from "@cogore/study/session";
import { type ReactNode, useEffect, useRef, useState } from "react";
import { feedback } from "../../lib/feedback";
import { useMessages } from "../../lib/i18n";
import { recordAnswer, saveRows } from "../../state/study";
import { QuestionForm } from "../placement/QuestionForm";
import { beginning, type QuizProgress, quizRow, resumeQuiz } from "../study/lesson/quiz";

export default function LessonQuiz({
  lesson,
  questions: paced,
  children,
}: {
  lesson: string;
  questions: (QuestionView & { sourceIndex: number })[];
  children: ReactNode;
}) {
  const { t } = useMessages();
  const count = paced.length;
  const [progress, setProgress] = useState<QuizProgress>();
  const [next, setNext] = useState<QuizProgress>();
  const [busy, setBusy] = useState(false);
  const [failed, setFailed] = useState(false);
  const root = useRef<HTMLDivElement>(null);
  const started = useRef(0);
  const focus = useRef(false);
  useEffect(() => {
    void resumeQuiz(lesson, count)
      .then(setProgress)
      .catch(() => setProgress(beginning));
  }, [lesson, count]);
  useEffect(() => {
    if (!progress) return;
    started.current = performance.now();
    if (focus.current) {
      root.current?.focus({ preventScroll: true });
      root.current?.closest(".quiz")?.scrollIntoView({ block: "start" });
    }
  }, [progress]);
  if (!progress) return children;
  // Existing checkpoints count answered questions in the original lesson order.
  const questions = progress.paced
    ? paced
    : [...paced].sort((a, b) => a.sourceIndex - b.sourceIndex);
  const { index, right } = progress;
  const question = questions[index];
  const missed = count - right;
  const save = async (value: QuizProgress) => {
    setBusy(true);
    setFailed(false);
    try {
      if (question)
        await recordAnswer(
          {
            lesson,
            question: question.id,
            source: "lesson",
            correct: value.combo > 0,
            ms: Math.round(performance.now() - started.current),
          },
          value.combo,
          [quizRow(lesson, value)],
        );
      else await saveRows([quizRow(lesson, null)]);
      if (!question) {
        focus.current = true;
        setProgress(beginning);
      }
    } catch {
      setFailed(true);
    } finally {
      setBusy(false);
    }
  };
  const answered = next ? next.index : index;
  return (
    <div ref={root} tabIndex={-1}>
      <span className="place" aria-hidden="true">
        {questions.map((item, at) => (
          <span
            key={item.id}
            data-lit={at < answered ? "" : undefined}
            data-now={at === index ? "" : undefined}
          />
        ))}
      </span>
      {questions.map((item, at) => (
        <div
          key={item.id}
          className="quiz-question"
          data-key={JSON.stringify(keyOf(item))}
          hidden={index !== at}
          data-active={index === at ? true : undefined}
          data-verdict={index === at && next ? (next.combo ? "right" : "wrong") : undefined}
        >
          {index === at && question && (
            <>
              <p className="quiz-place">{t("lessons.question", { number: index + 1, count })}</p>
              <QuestionForm
                key={question.id}
                question={question}
                t={t}
                mode="lesson"
                busy={busy || failed}
                combo={next?.combo ?? 0}
                number={(value) => String(value)}
                next={t(index + 1 < count ? "lessons.nextQuestion" : "lessons.seeResult")}
                onAnswer={(outcome) => {
                  const correct = outcome === "right";
                  const value = {
                    paced: !!progress.paced,
                    index: index + 1,
                    right: right + Number(correct),
                    combo: correct ? progress.combo + 1 : 0,
                  };
                  feedback(correct ? "right" : "wrong", { combo: value.combo });
                  setNext(value);
                  void save(value);
                }}
                onNext={() => {
                  if (!next) return;
                  if (next.index === count) {
                    feedback(next.right === count ? "perfect" : "finish");
                    root.current?.dispatchEvent(
                      new CustomEvent("cogore:quiz", {
                        bubbles: true,
                        detail: { right: next.right },
                      }),
                    );
                  }
                  focus.current = true;
                  setProgress(next);
                  setNext(undefined);
                }}
              />
            </>
          )}
        </div>
      ))}
      {!question && (
        <div className="quiz-result">
          <p className="quiz-score" data-score-line>
            {t("lessons.score", { right, count })}
          </p>
          <p>
            {t(
              missed ? (missed === 1 ? "lessons.missedOne" : "lessons.missed") : "lessons.perfect",
              { count: missed },
            )}
          </p>
          <button
            type="button"
            className="btn btn-secondary"
            disabled={busy}
            onClick={() => void save(beginning)}
          >
            {t("lessons.again")}
          </button>
        </div>
      )}
      {failed && (
        <div role="alert">
          {t("practice.save")}
          {next && (
            <button className="btn btn-secondary" type="button" onClick={() => void save(next)}>
              {t("practice.retrySave")}
            </button>
          )}
        </div>
      )}
    </div>
  );
}
