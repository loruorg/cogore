import { advance } from "@cogore/study/session";
import type { ReactNode } from "react";
import { useEffect, useRef, useState } from "react";
import { Icon } from "../../components/Icon";
import { feedback } from "../../lib/feedback";
import { useMessages } from "../../lib/i18n";
import { quietOn } from "../../lib/quiet";
import { type GameSnapshot, type Reward, reward } from "../../state/game";
import { recordAnswer, saveRows, studyOwner } from "../../state/study";
import { cardParts } from "../../state/study-review";
import { QuestionForm } from "../placement/QuestionForm";
import { Finish } from "./Finish";
import { checkpoint, loadSession, type Route, type Run, rating, type Session } from "./session";
import "../game/game.css";

function celebrate(change: Reward) {
  if (quietOn()) return;
  if (change.streak) feedback("streak");
  if (change.chest) feedback("chest");
  if (change.level) feedback("level");
}

function Play({ session, children }: { session: Session; children?: ReactNode }) {
  const { t } = useMessages();
  const { exercises, key } = session;
  const [run, setRun] = useState(session.run);
  const [after, setAfter] = useState<Run>();
  const [finished, setFinished] = useState<GameSnapshot>();
  const [busy, setBusy] = useState(false);
  const [retry, setRetry] = useState<() => void>();
  const [leave, setLeave] = useState(false);
  const start = useRef(performance.now());
  const main = useRef<HTMLDivElement>(null);
  const { entries, progress } = run;
  const total = entries.length;
  const index = progress.queue[0] ?? -1;
  const item = entries[index];
  const question = exercises[index];
  const done = total - (after ?? run).progress.queue.length;
  useEffect(() => {
    start.current = performance.now();
    if (run.progress.attempts > 0) {
      scrollTo(0, 0);
      main.current?.focus({ preventScroll: true });
    }
  }, [run]);
  useEffect(() => {
    if (!busy && leave && !retry) location.assign(session.leave);
  }, [busy, leave, retry, session]);

  const save = async (action: () => Promise<void>) => {
    setBusy(true);
    setRetry(undefined);
    try {
      if (session.owner !== studyOwner()) return location.reload();
      await action();
    } catch {
      setRetry(() => () => void save(action));
    } finally {
      setBusy(false);
    }
  };
  const answer = (right: boolean) => {
    if (!item || !question || busy || after) return;
    const ms = Math.round(performance.now() - start.current);
    const progressNow = advance(progress, right, entries, ms);
    feedback(right ? "right" : "wrong", { combo: progressNow.combo });
    const next = { ...run, progress: progressNow };
    setAfter(next);
    const { kind, id } = cardParts(item.key);
    const source =
      kind === "drill"
        ? "drill"
        : kind === "question" && !session.review.rows.has(item.key)
          ? "lesson"
          : "review";
    const answer = {
      lesson: item.lesson,
      question: source === "lesson" ? question.id : source === "drill" ? id : item.key,
      source,
      correct: right,
      ms,
    } as const;
    let change: Reward | undefined;
    void save(async () => {
      if (!change) {
        const rows = progress.attempts < total ? await rating(session, item, right) : [];
        change = await recordAnswer(answer, progressNow.combo, [...rows, checkpoint(key, next)]);
        celebrate(change);
      }
      const saved = { ...next, xp: run.xp + change.xp };
      if (change.xp) await saveRows([checkpoint(key, saved)]);
      setAfter(saved);
    });
  };
  const go = () => {
    if (busy || retry) return;
    const current = after ?? run;
    if (current.progress.queue.length) {
      setRun(current);
      setAfter(undefined);
      return;
    }
    const perfect = current.progress.attempts === total;
    void save(async () => {
      const change = await reward({ act: "session", perfect }, [checkpoint(key, null)]);
      feedback(perfect ? "perfect" : "finish");
      celebrate(change);
      setRun({ ...current, xp: current.xp + change.xp });
      setFinished(change.after);
    });
  };
  if (finished) return <Finish run={run} game={finished} next={session.next} t={t} />;
  if (!total)
    return (
      <section className="practice-empty">
        {children}
        <h1 className="sr-only">{t("practice.title")}</h1>
        <p>{t(session.mistakesOnly ? "practice.noMisses" : "practice.noExercises")}</p>
        <a className="btn btn-primary btn-lg" href="/practice">
          {t("practice.begin")}
        </a>
      </section>
    );
  return (
    <div className="practice-screen" ref={main} tabIndex={-1}>
      <h1 className="sr-only">{t("practice.title")}</h1>
      <header className="practice-top">
        <a
          href={session.leave}
          aria-label={t("practice.leave")}
          onClick={(e) => {
            if (busy) {
              e.preventDefault();
              setLeave(true);
            }
          }}
        >
          <Icon name="close" />
        </a>
        <div
          role="progressbar"
          aria-label={t("practice.progress")}
          aria-valuemin={0}
          aria-valuemax={total}
          aria-valuenow={done}
          className="practice-bar"
        >
          <span style={{ transform: `scaleX(${done / total})` }} />
        </div>
        <span className="tabular">
          {done}/{total}
        </span>
      </header>
      {question ? (
        <QuestionForm
          key={progress.attempts}
          question={question}
          mode="practice"
          t={t}
          number={(n) => String(n)}
          next={t(done === total ? "practice.finish" : "practice.continue")}
          combo={after?.progress.combo ?? 0}
          retrying={progress.attempts >= total}
          busy={busy || !!retry}
          onAnswer={(value) => answer(value === "right")}
          onNext={go}
        />
      ) : (
        <section className="practice-empty">
          <h2>{t("practice.done")}</h2>
          <p>
            {t("practice.accuracy")} {progress.firstRight}/{total}
          </p>
          <button
            className="btn btn-primary btn-lg"
            type="button"
            disabled={busy || !!retry}
            onClick={go}
          >
            {t("practice.finish")}
          </button>
        </section>
      )}
      {retry && (
        <div role="alert">
          {t("practice.save")}{" "}
          <button className="btn btn-secondary" type="button" onClick={retry}>
            {t("practice.retrySave")}
          </button>
        </div>
      )}
    </div>
  );
}
export default function PracticeApp({ paths, children }: { paths: Route[]; children?: ReactNode }) {
  const { t } = useMessages();
  const [session, setSession] = useState<Session>();
  const [failed, setFailed] = useState(false);
  useEffect(() => {
    document.documentElement.setAttribute("data-game-own", "");
    document.documentElement.toggleAttribute("data-quiet", quietOn());
    const reload = () => location.reload();
    const skip = () => {
      for (const a of document.querySelector(".practice")?.getAnimations({ subtree: true }) ?? [])
        if (a.playbackRate && a.effect?.getComputedTiming().endTime !== Infinity) a.finish();
    };
    document.addEventListener("cogore:player", reload);
    addEventListener("keydown", skip, true);
    addEventListener("pointerdown", skip, true);
    void loadSession(paths)
      .then(setSession)
      .catch(() => setFailed(true));
    return () => {
      document.removeEventListener("cogore:player", reload);
      removeEventListener("keydown", skip, true);
      removeEventListener("pointerdown", skip, true);
    };
  }, [paths]);
  if (failed)
    return (
      <div className="practice-empty">
        <p role="alert">{t("practice.load")}</p>
        <button className="btn btn-primary btn-lg" type="button" onClick={() => location.reload()}>
          {t("practice.retry")}
        </button>
      </div>
    );
  return session ? (
    <Play session={session}>{children}</Play>
  ) : (
    <div className="practice-empty" aria-busy="true">
      <h1>{t("practice.title")}</h1>
      <p>{t("practice.about")}</p>
    </div>
  );
}
