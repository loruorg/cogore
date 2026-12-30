import { localeTags } from "@cogore/i18n";
import {
  advance,
  cardsLeft,
  forecast,
  type Grade,
  grades,
  isLeech,
  newLeft,
  nextCard,
  type Schedule,
  type Session,
  without,
} from "@cogore/study/review";
import type { ReactNode } from "react";
import { lazy, Suspense, useCallback, useEffect, useRef, useState } from "react";
import { Icon } from "../../components/Icon";
import { feedback } from "../../lib/feedback";
import { useMessages } from "../../lib/i18n";
import { studyOwner } from "../../state/study";
import { claimGuestStudy, hasGuestStudy } from "../../state/study-data";
import { pauseCard, saveRating, type Undo, undoRating } from "../../state/study-review";
import { Back, Front } from "./CardFace";
import { interval } from "./interval";
import { loadReview, type ReviewData, sessionOf } from "./load";

const ManagePanel = lazy(() => import("./ManagePanel"));
export const views = ["review", "cards", "stats", "settings"] as const;
export type View = (typeof views)[number];

interface Step {
  session: Session;
  schedule: Schedule | null;
  undo: Undo;
}
/** The learner asked for more new cards than the daily limit. */
const extra = 10;

export default function ReviewApp({ children }: { children?: ReactNode }) {
  const { t, locale } = useMessages();
  const tag = localeTags[locale];
  const number = (value: number) =>
    new Intl.NumberFormat(tag, { maximumSignificantDigits: 6 }).format(value);
  const [view, setView] = useState<View>("review");
  const [data, setData] = useState<ReviewData | null>(null);
  const [failed, setFailed] = useState(false);
  const [session, setSession] = useState<Session | null>(null);
  const [key, setKey] = useState<string | null>(null);
  const [open, setOpen] = useState(false);
  const [steps, setSteps] = useState<Step[]>([]);
  const [reopened, setReopened] = useState<{ id: string; title: string } | null>(null);
  const [guest, setGuest] = useState(false);
  const [unmoved, setUnmoved] = useState(false);
  const [saveFailed, setSaveFailed] = useState(false);
  const [full, setFull] = useState(false);
  const [more, setMore] = useState(0);
  const busy = useRef(false);
  /** Cards that the learner knew in a row: the sound climbs with them. */
  const known = useRef(0);
  const answer = useRef<HTMLDivElement>(null);
  const card = useRef<HTMLElement>(null);

  const start = useCallback((from: ReviewData, bonus: number) => {
    const now = Date.now();
    const next = sessionOf(from, bonus, now);
    setSession(next);
    setKey(nextCard(next, now));
    setOpen(false);
    setSteps([]);
    setReopened(null);
  }, []);
  const load = useCallback(async () => {
    setFailed(false);
    try {
      const next = await loadReview();
      setData(next);
      start(next, 0);
      setMore(0);
      setGuest(await hasGuestStudy());
    } catch {
      setFailed(true);
    }
  }, [start]);
  useEffect(() => {
    if (location.hash === "#exchange") setView("cards");
    void load();
    // A sign-in or sign-out changes whose cards these are.
    const reload = () => void load();
    document.addEventListener("cogore:player", reload);
    return () => document.removeEventListener("cogore:player", reload);
  }, [load]);

  useEffect(() => {
    const read = () => {
      if (studyOwner())
        void import("../../state/study-sync").then((module) => module.studyIsFull()).then(setFull);
      else setFull(false);
    };
    read();
    for (const name of ["cogore:player", "cogore:study-full"])
      document.addEventListener(name, read);
    return () => {
      for (const name of ["cogore:player", "cogore:study-full"])
        document.removeEventListener(name, read);
    };
  }, []);

  const item = data?.items.find((entry) => entry.key === key) ?? null;
  const face = item && data?.faceOf(item);
  const lesson = data?.graph.lessons.find((entry) => entry.id === item?.lesson);

  const go = (next: Session, now: number) => {
    setSession(next);
    setKey(nextCard(next, now));
    setOpen(false);
  };
  const flip = () => {
    feedback("flip");
    setOpen(true);
  };
  const rate = async (grade: Grade) => {
    if (!data || !item || !session || !open || busy.current) return;
    busy.current = true;
    known.current = grade < 3 ? 0 : known.current + 1;
    feedback(grade === 1 ? "near" : "right", { combo: known.current });
    setSaveFailed(false);
    try {
      const now = Date.now();
      const schedule = data.scheduler.rate(item.key, item.schedule, grade, now);
      const undo = await saveRating(item, grade, schedule, now, lesson?.track);
      setSteps((all) => [...all, { session, schedule: item.schedule, undo }]);
      item.schedule = schedule;
      let next = advance(session, item.key, schedule);
      setReopened(null);
      if (undo.lesson) {
        // The other cards of the lesson wait until the learner has done it.
        const rest = data.items.filter(
          (entry) => entry.lesson === item.lesson && entry.key !== item.key,
        );
        next = without(next, new Set(rest.map((entry) => entry.key)));
        setReopened(lesson ?? null);
      }
      go(next, now);
      if (!nextCard(next, now)) feedback("finish");
    } catch {
      setSaveFailed(true);
    } finally {
      busy.current = false;
    }
  };
  const undo = async () => {
    const last = steps.at(-1);
    if (!last || !data || busy.current) return;
    busy.current = true;
    setSaveFailed(false);
    try {
      feedback("undo");
      known.current = 0;
      await undoRating(last.undo);
      const back = data.items.find((entry) => entry.key === last.undo.key);
      if (back) back.schedule = last.schedule;
      setSteps((all) => all.slice(0, -1));
      setSession(last.session);
      setKey(last.undo.key);
      setOpen(true);
      setReopened(null);
    } catch {
      setSaveFailed(true);
    } finally {
      busy.current = false;
    }
  };
  const pause = async () => {
    if (!item || !session) return;
    await pauseCard(item.key, true);
    item.paused = true;
    go(without(session, new Set([item.key])), Date.now());
  };

  useEffect(() => {
    if (view !== "review") return;
    const press = (event: KeyboardEvent) => {
      if (event.ctrlKey || event.metaKey || event.altKey || event.repeat) return;
      const target = event.target as HTMLElement;
      if (target.closest("input, textarea, select, dialog, [role=dialog]")) return;
      if (event.key === "u" || event.key === "U") {
        event.preventDefault();
        void undo();
      } else if ((event.key === " " || event.key === "Enter") && item && !open) {
        // Space on another control presses that control.
        if (target.closest("a, button") && !target.closest(".review-show")) return;
        event.preventDefault();
        flip();
      } else if (open && ["1", "2", "3", "4"].includes(event.key)) {
        event.preventDefault();
        void rate(Number(event.key) as Grade);
      }
    };
    addEventListener("keydown", press);
    return () => removeEventListener("keydown", press);
  });
  // The answer takes the focus, then the next question, so a screen reader reads each one.
  const shown = useRef(false);
  useEffect(() => {
    if (!key) return;
    if (open) {
      answer.current?.focus({ preventScroll: true });
      answer.current?.scrollIntoView({ block: "nearest" });
    } else if (shown.current) {
      card.current?.focus({ preventScroll: true });
      card.current?.scrollIntoView({ block: "nearest" });
    }
    shown.current = true;
  }, [key, open]);
  // A card in a learning step can come due while the page waits.
  useEffect(() => {
    if (key || !session?.learning.length) return;
    const timer = setInterval(() => setKey(nextCard(session, Date.now())), 5_000);
    return () => clearInterval(timer);
  }, [key, session]);

  const change = (next: View) => {
    if (next !== "cards" && location.hash === "#exchange")
      history.replaceState(null, "", location.pathname);
    setView(next);
    if (next === "review") void load();
  };

  const next = item && data ? data.scheduler.preview(item.key, item.schedule, Date.now()) : null;
  return (
    <div className="review">
      <div className="review-top">
        <h1>{t("review.title")}</h1>
        <nav className="review-views" aria-label={t("review.views")}>
          {views.map((name) => (
            <button
              key={name}
              type="button"
              aria-current={view === name ? "page" : undefined}
              onClick={() => change(name)}
            >
              {t(`review.view.${name}`)}
            </button>
          ))}
        </nav>
      </div>

      {guest && (
        <p className="review-note">
          <span role="status">{t(unmoved ? "review.guestFailed" : "review.guest")}</span>
          <button
            className="btn btn-text"
            type="button"
            onClick={() =>
              void claimGuestStudy().then((moved) => (moved ? load() : setUnmoved(true)))
            }
          >
            {t("review.guestAdd")}
          </button>
        </p>
      )}

      {saveFailed && <p role="alert">{t("practice.save")}</p>}
      {full && <p className="review-note">{t("review.full")}</p>}

      {view !== "review" && data && (
        <Suspense fallback={<div className="review-wait" />}>
          <ManagePanel
            key={studyOwner()}
            companion={children}
            view={view}
            data={data}
            onChange={load}
            t={t}
            tag={tag}
          />
        </Suspense>
      )}
      {failed && (
        <div className="review-empty">
          <h2>{t("review.failed")}</h2>
          <p>{t("review.failedLead")}</p>
          <button className="btn btn-primary btn-lg" type="button" onClick={() => void load()}>
            {t("review.retry")}
          </button>
        </div>
      )}
      {!failed && !data && <div className="review-wait" aria-busy="true" />}

      {view === "review" && data && item && face && session && (
        <>
          <section
            className="review-card"
            ref={card}
            tabIndex={-1}
            aria-label={t("review.card", { left: cardsLeft(session) })}
          >
            <div className="review-front">
              <Front face={face} t={t} />
              {!open && (face.kind === "html" || face.kind === "own") && (
                <p className="review-instruction">{t("practice.reviewPrompt")}</p>
              )}
            </div>
            {open && (
              <div className="review-back" ref={answer} tabIndex={-1}>
                <Back face={face} number={number} t={t} />
                {lesson && (
                  <p className="review-source">
                    <a href={`/lessons/${lesson.id}`}>{lesson.title}</a>
                  </p>
                )}
                {isLeech(item.schedule) && (
                  <p className="review-leech">
                    <span>{t(lesson ? "review.leech" : "review.leechOwn")}</span>
                    <button className="btn btn-text" type="button" onClick={() => void pause()}>
                      {t("review.pause")}
                    </button>
                  </p>
                )}
              </div>
            )}
          </section>
          <div className="review-act">
            {open && next ? (
              <fieldset className="review-grades" aria-label={t("review.rate")}>
                <legend>{t("practice.reviewRate")}</legend>
                {grades.map((grade) => (
                  <button
                    key={grade}
                    type="button"
                    data-key={grade}
                    aria-keyshortcuts={String(grade)}
                    onClick={() => void rate(grade)}
                  >
                    <strong>{t(`review.grade.${grade}`)}</strong>
                    <span>{interval(next[grade], tag)}</span>
                  </button>
                ))}
              </fieldset>
            ) : (
              <button className="btn btn-primary btn-lg review-show" type="button" onClick={flip}>
                {t("review.show")}
              </button>
            )}
          </div>
        </>
      )}
      {view === "review" && data && !item && session && (
        <Done
          companion={children}
          data={data}
          session={session}
          rated={steps.length}
          onMore={() => {
            setMore(more + extra);
            start(data, more + extra);
          }}
          bonus={more}
          tag={tag}
          t={t}
        />
      )}
      {view === "review" && data && (
        <div className="review-foot">
          {steps.length > 0 && (
            <button
              className="btn btn-text"
              type="button"
              aria-keyshortcuts="u"
              onClick={() => void undo()}
            >
              <Icon name="undo" />
              {t("review.undo")}
            </button>
          )}
          <span aria-live="polite">
            {reopened ? (
              <a href={`/lessons/${reopened.id}`}>
                {t("review.reopened", { title: reopened.title })}
              </a>
            ) : data.missing ? (
              t("review.missing")
            ) : null}
          </span>
          {session && item && (
            <span className="review-left">{t("review.left", { left: cardsLeft(session) })}</span>
          )}
        </div>
      )}
    </div>
  );
}

interface DoneProps {
  companion?: ReactNode;
  data: ReviewData;
  session: Session;
  rated: number;
  bonus: number;
  onMore(): void;
  tag: string;
  t: ReturnType<typeof useMessages>["t"];
}
/** Nothing to review now: what to do next. */
function Done({ companion, data, session, rated, bonus, onMore, tag, t }: DoneProps) {
  const now = Date.now();
  const soon = session.learning[0];
  if (!data.items.length)
    return (
      <div className="review-empty">
        {companion}
        <p>{t("study.reviewEmpty")}</p>
        <a className="btn btn-primary btn-lg" href="/paths">
          {t("review.choosePath")}
        </a>
      </div>
    );
  const waiting = data.items.filter((item) => !item.schedule && !item.paused).length;
  const limited = waiting > 0 && newLeft(data.items, data.settings.newPerDay + bonus, now) === 0;
  const tomorrow = forecast(data.items, now, 2)[1] ?? 0;
  return (
    <div className="review-empty">
      {rated ? <h2>{t("review.doneNow")}</h2> : companion}
      <p>
        {soon
          ? t("review.soon", { time: interval(Math.max(60_000, soon.due - now), tag) })
          : t("review.tomorrow", { count: tomorrow })}
      </p>
      <div className="review-next">
        {limited ? (
          <button className="btn btn-primary btn-lg" type="button" onClick={onMore}>
            {t("review.more", { count: Math.min(extra, waiting) })}
          </button>
        ) : (
          <a className="btn btn-primary btn-lg" href="/paths">
            {t("review.goOn")}
          </a>
        )}
      </div>
    </div>
  );
}
