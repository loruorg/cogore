import { spokenIsGood } from "@cogore/study/interview";
import type { ReactNode } from "react";
import { useCallback, useEffect, useRef, useState } from "react";
import { Icon } from "../../components/Icon";
import { feedback } from "../../lib/feedback";
import { useMessages } from "../../lib/i18n";
import { recordAnswer } from "../../state/study";
import { keepRound, readRound } from "../practice/round";
import { DayStart } from "./Day";
import type { Clips, DayCase, Spoken } from "./data";
import { InlineHtml } from "./Html";
import { type Recorder, Recording, useRecorder } from "./Recorder";
import { Clock, clockText, Replay, Stage, VoiceSwitch } from "./Stage";
import { useClips, useVoice, type Voice } from "./voice";

interface Answered {
  question: Spoken;
  strong: number;
  weak: number;
  good: boolean;
}
type View =
  | { kind: "setup"; problem?: "failed" | "none" }
  | { kind: "loading" }
  | {
      kind: "round";
      until: number | null;
      questions: Spoken[];
      index: number;
      answered: Answered[];
    }
  | { kind: "result"; answered: Answered[] };
const perRound = 5;
type Saved = { until: number | null; ids: string[]; ratings: Omit<Answered, "question">[] };
const spokenId = (question: Spoken) => `${question.lesson}/${question.id}`;

function draw(all: readonly Spoken[], track: string, level: string): Spoken[] {
  const pool = all.filter(
    (item) => (!track || item.track === track) && (!level || item.level === level),
  );
  for (let i = pool.length - 1; i > 0; i--) {
    const j = Math.floor(Math.random() * (i + 1));
    [pool[i], pool[j]] = [pool[j] as Spoken, pool[i] as Spoken];
  }
  // One question per lesson first, so a round covers five subjects.
  const seen = new Set<string>();
  const first = pool.filter((item) => !seen.has(item.lesson) && seen.add(item.lesson));
  return [...first, ...pool.filter((item) => !first.includes(item))].slice(0, perRound);
}

function WarmClock({ until }: { until: number }) {
  const { t } = useMessages();
  const [now, setNow] = useState(() => Date.now());
  useEffect(() => {
    const timer = setInterval(() => setNow(Date.now()), 1000);
    return () => clearInterval(timer);
  }, []);
  return (
    <Clock total={180000} left={until - now}>
      {now < until ? clockText(until - now) : t("interview.room.now")}
    </Clock>
  );
}

function Question({
  question,
  recorder,
  voice,
  last,
  onNext,
}: {
  question: Spoken;
  recorder: Recorder;
  voice: Voice;
  last: boolean;
  onNext: (answered: Answered) => void;
}) {
  const { t } = useMessages();
  const [open, setOpen] = useState(false);
  const [strong, setStrong] = useState<number[]>([]);
  const [weak, setWeak] = useState<number[]>([]);
  const heading = useRef<HTMLHeadingElement>(null);
  const compare = useRef<HTMLDivElement>(null);
  useEffect(() => {
    heading.current?.focus({ preventScroll: true });
    heading.current?.closest(".spoken-round")?.scrollIntoView({ block: "start" });
  }, []);
  useEffect(() => {
    if (open) {
      compare.current?.focus({ preventScroll: true });
      heading.current?.closest(".spoken-round")?.scrollIntoView({ block: "start" });
    }
  }, [open]);
  const toggle = (list: number[], index: number) =>
    list.includes(index) ? list.filter((item) => item !== index) : [...list, index];
  const boxes = (
    texts: readonly string[],
    list: number[],
    set: (list: number[]) => void,
    title: string,
  ) => (
    <fieldset>
      <legend>{title}</legend>
      {texts.map((text, index) => (
        <label key={text}>
          <input
            type="checkbox"
            checked={list.includes(index)}
            onChange={() => set(toggle(list, index))}
          />
          <InlineHtml html={text} />
        </label>
      ))}
    </fieldset>
  );
  return (
    <div className="spoken-question">
      <Stage
        voice={voice}
        kind="spoken"
        hash={question.clips.open}
        t={t}
        disabled={recorder.busy}
        action={recorder.busy ? "listen" : weak.length ? "turn" : strong.length ? "ask" : "rest"}
      >
        <h3 ref={heading} tabIndex={-1}>
          <InlineHtml html={question.prompt} />
        </h3>
      </Stage>
      <Recording voice={voice} recorder={recorder} id={`${question.lesson}-${question.id}`} t={t} />
      {open ? (
        <div className="spoken-compare" ref={compare} tabIndex={-1}>
          <div className="room-controls">
            <h4>{t("interview.room.strong")}</h4>
            <Replay
              voice={voice}
              t={t}
              hash={question.clips.example}
              example
              disabled={recorder.busy}
            />
          </div>
          <p className="case-muted">{t("practice.spokenRule")}</p>
          {boxes(question.strong, strong, setStrong, t("interview.spoken.strong"))}
          {boxes(question.weak, weak, setWeak, t("interview.spoken.weak"))}
          <h4>{t("interview.spoken.followUps")}</h4>
          <ul>
            {question.followUps.map((text, index) => (
              <li key={text}>
                <InlineHtml html={text} />
                <Replay
                  voice={voice}
                  hash={question.clips[`turn${index}`]}
                  t={t}
                  disabled={recorder.busy}
                />
              </li>
            ))}
          </ul>
          <button
            className="btn btn-primary btn-lg"
            type="button"
            onClick={() =>
              onNext({
                question,
                strong: strong.length,
                weak: weak.length,
                good: spokenIsGood(strong.length, question.strong.length, weak.length),
              })
            }
          >
            {t(last ? "interview.spoken.finish" : "interview.spoken.next")}
          </button>
        </div>
      ) : (
        <>
          <p className="case-muted">{t("interview.spoken.aloud")}</p>
          <button
            className="btn btn-primary btn-lg"
            type="button"
            onClick={() => {
              recorder.stop();
              voice.stop();
              feedback("flip");
              setOpen(true);
            }}
          >
            {t("interview.spoken.reveal")}
          </button>
        </>
      )}
    </div>
  );
}

/** A mixed round of spoken questions. The bank loads when the round starts. */
export default function SpokenApp({
  tracks,
  clips,
  day,
  children,
}: {
  clips: Clips;
  day: DayCase[];
  children?: ReactNode;
  tracks: { id: string; title: string }[];
}) {
  const { t } = useMessages();
  const [view, setView] = useState<View>({ kind: "setup" });
  const voice = useVoice();
  const recorder = useRecorder(voice);
  const [saveFailed, setSaveFailed] = useState(false);
  const cached = useClips(
    view.kind === "round" ? [clips, ...view.questions.map((question) => question.clips)] : [],
    voice.on,
  );
  const [ready, setReady] = useState(false);
  const [track, setTrack] = useState("");
  const [level, setLevel] = useState("");
  const bank = useRef<Spoken[]>(undefined);
  const result = useRef<HTMLHeadingElement>(null);
  const loadBank = useCallback(async () => {
    if (!bank.current) {
      const response = await fetch("/interview/questions.json");
      if (!response.ok) throw new Error(String(response.status));
      const questions: Spoken[] = await response.json();
      // A saved question bank can predate the recordings.
      bank.current = questions.map((item) => ({ ...item, clips: item.clips ?? {} }));
    }
    return bank.current;
  }, []);
  useEffect(() => {
    setReady(true);
    const saved = readRound<Saved>("spoken");
    if (!Array.isArray(saved?.ids) || !Array.isArray(saved.ratings)) {
      keepRound("spoken");
      return;
    }
    let active = true;
    setView({ kind: "loading" });
    void loadBank()
      .then((bank) => {
        if (!active) return;
        const questions = saved.ids.flatMap((id) => bank.find((q) => spokenId(q) === id) ?? []);
        const answered = saved.ratings.flatMap((row, i) => {
          const question = questions[i];
          return question ? [{ ...row, question }] : [];
        });
        if (questions.length !== saved.ids.length || answered.length >= questions.length) {
          keepRound("spoken");
          setView({ kind: "setup" });
        } else
          setView({
            kind: "round",
            questions,
            index: answered.length,
            answered,
            until: typeof saved.until === "number" ? saved.until : null,
          });
      })
      .catch(() => {
        if (active) setView({ kind: "setup", problem: "failed" });
      });
    return () => {
      active = false;
    };
  }, [loadBank]);
  useEffect(() => {
    if (view.kind === "round")
      keepRound("spoken", {
        until: view.until,
        ids: view.questions.map(spokenId),
        ratings: view.answered.map(({ strong, weak, good }) => ({ strong, weak, good })),
      } satisfies Saved);
    if (view.kind === "result") keepRound("spoken");
  }, [view]);
  useEffect(() => {
    if (view.kind === "result") result.current?.focus();
  }, [view.kind]);

  const start = async (warm = false) => {
    setSaveFailed(false);
    setView({ kind: "loading" });
    try {
      const questions = draw(await loadBank(), track, level).slice(0, warm ? 1 : perRound);
      voice.play(questions[0]?.clips.open);
      setView(
        questions.length
          ? {
              kind: "round",
              questions,
              index: 0,
              answered: [],
              until: warm ? Date.now() + 180000 : null,
            }
          : { kind: "setup", problem: "none" },
      );
    } catch {
      setView({ kind: "setup", problem: "failed" });
    }
  };

  if (view.kind === "round") {
    const { questions, index, answered } = view;
    const question = questions[index];
    if (!question) return null;
    const last = index === questions.length - 1;
    return (
      <div className="spoken-round">
        <div className="spoken-bar">
          {view.until ? (
            <WarmClock until={view.until} />
          ) : (
            <p className="tabular">
              {t("interview.spoken.position", { number: index + 1, total: questions.length })}
            </p>
          )}
          {cached && <span className="room-cached">{t("interview.room.saved")}</span>}
          <button
            className="btn btn-text"
            type="button"
            onClick={() => {
              recorder.reset();
              keepRound("spoken");
              voice.play(answered.length ? clips.close : undefined);
              setView(answered.length ? { kind: "result", answered } : { kind: "setup" });
            }}
          >
            {t("interview.spoken.end")}
          </button>
        </div>
        <Question
          key={`${question.lesson}/${question.id}`}
          question={question}
          recorder={recorder}
          voice={voice}
          last={last}
          onNext={(answer) => {
            feedback(last ? "finish" : answer.good ? "right" : "near");
            void recordAnswer({
              lesson: question.lesson,
              question: question.id,
              correct: answer.good,
              source: "interview",
            }).catch(() => setSaveFailed(true));
            if (last) recorder.reset();
            else recorder.stop();
            voice.play(last ? clips.close : questions[index + 1]?.clips.open);
            const all = [...answered, answer];
            setView(
              last
                ? { kind: "result", answered: all }
                : { kind: "round", questions, index: index + 1, answered: all, until: null },
            );
          }}
        />
        {answered.some(({ question: item }) => recorder.takes[`${item.lesson}-${item.id}`]) && (
          <details className="room-details">
            <summary>{t("interview.room.reviewTakes")}</summary>
            {answered.map(({ question: item }) => {
              const id = `${item.lesson}-${item.id}`;
              return (
                recorder.takes[id] && (
                  <div key={id}>
                    <InlineHtml html={item.prompt} />
                    <Recording recorder={recorder} voice={voice} id={id} t={t} readOnly />
                  </div>
                )
              );
            })}
          </details>
        )}
      </div>
    );
  }
  if (view.kind === "result")
    return (
      <div className="spoken-result">
        <h3 ref={result} tabIndex={-1}>
          {t("interview.spoken.result", {
            good: view.answered.filter((item) => item.good).length,
            total: view.answered.length,
          })}
        </h3>
        <Stage kind="spoken" voice={voice} hash={clips.close} t={t}>
          {t("interview.say.spokenClose")}
        </Stage>
        {saveFailed && <p role="alert">{t("interview.room.unsaved")}</p>}
        <ul>
          {view.answered.map(({ question, strong, weak, good }) => (
            <li key={`${question.lesson}/${question.id}`}>
              <span data-state={good ? "ok" : "hot"}>
                <Icon name={good ? "pass" : "fail"} />
              </span>
              <div>
                <a href={`/lessons/${question.lesson}`}>{question.title}</a>
                <p className="case-muted">
                  {t(good ? "interview.spoken.good" : "interview.spoken.poor")},{" "}
                  {t("interview.spoken.marks", { count: strong, total: question.strong.length })}
                  {weak > 0 && <>. {t("practice.spokenWeak", { count: weak })}</>}
                </p>
              </div>
            </li>
          ))}
        </ul>
        <button
          className="btn btn-primary btn-lg"
          type="button"
          onClick={() => {
            voice.stop();
            setView({ kind: "setup" });
          }}
        >
          {t("interview.spoken.again")}
        </button>
      </div>
    );
  return (
    <>
      <div className="room-launch">
        <button
          className="btn btn-primary btn-lg"
          type="button"
          disabled={!ready || view.kind === "loading"}
          onClick={() => void start(true)}
        >
          {t("interview.room.warm")}
        </button>
        <VoiceSwitch voice={voice} t={t} />
      </div>
      <p className="case-muted">{t("interview.room.warmLead")}</p>
      <form
        className="spoken-setup"
        onChange={() => view.kind === "setup" && view.problem && setView({ kind: "setup" })}
        onSubmit={(event) => {
          event.preventDefault();
          void start();
        }}
      >
        <label>
          <span>{t("interview.spoken.subjects")}</span>
          <select value={track} onChange={(event) => setTrack(event.target.value)}>
            <option value="">{t("interview.spoken.allSubjects")}</option>
            {tracks.map((item) => (
              <option key={item.id} value={item.id}>
                {item.title}
              </option>
            ))}
          </select>
        </label>
        <label>
          <span>{t("interview.spoken.level")}</span>
          <select value={level} onChange={(event) => setLevel(event.target.value)}>
            <option value="">{t("interview.room.all")}</option>
            <option value="senior">{t("interview.room.core")}</option>
            <option value="staff">{t("interview.room.advanced")}</option>
          </select>
        </label>
        <button
          className="btn btn-secondary btn-lg"
          type="submit"
          disabled={!ready || view.kind === "loading"}
        >
          {t(view.kind === "loading" ? "interview.spoken.loading" : "interview.spoken.start")}
        </button>
        {view.kind === "setup" && view.problem === "none" && (
          <div className="study-empty">
            {children}
            <p role="status">{t("interview.spoken.noMatch")}</p>
            <button
              className="study-link"
              type="button"
              onClick={() => {
                setLevel("");
                setTrack("");
                setView({ kind: "setup" });
              }}
            >
              {t("lessons.clear")}
            </button>
          </div>
        )}
        {view.kind === "setup" && view.problem === "failed" && (
          <p role="alert">{t("interview.spoken.failed")}</p>
        )}
      </form>
      <DayStart t={t} day={day} />
    </>
  );
}
