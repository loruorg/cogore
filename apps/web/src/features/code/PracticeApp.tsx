import { localeTags } from "@cogore/i18n";
import {
  type FormEvent,
  useCallback,
  useEffect,
  useRef,
  useState,
  useSyncExternalStore,
} from "react";
import { Icon } from "../../components/Icon";
import { ApiError } from "../../lib/api";
import { copyText } from "../../lib/clipboard";
import { feedback } from "../../lib/feedback";
import { type Translate, useMessages } from "../../lib/i18n";
import {
  createSession,
  deleteSession,
  isClosed,
  readSession,
  sendDebrief,
  uploadCommands,
} from "./api";
import { type Phase, phaseOf, polls, resumePhase, STEPS, stepOf } from "./flow";
import { type SavedSession, savedSession, saveSession } from "./local";
import { LANGUAGES, type Language, LEVELS, type Level } from "./session";

export interface PracticeProps {
  problem: { id: string; title: string };
  /** The rubric lines of the problem, in order, for the feedback table. */
  rubric: { id: string; criterion: string }[];
  selfReview: string[];
  /** Related board levels, for the last step. */
  levels: { title: string; href: string; meta: string }[];
}

const subscribe = (change: () => void) => {
  addEventListener("online", change);
  addEventListener("offline", change);
  return () => {
    removeEventListener("online", change);
    removeEventListener("offline", change);
  };
};
const useOnline = () =>
  useSyncExternalStore(
    subscribe,
    () => navigator.onLine,
    () => true,
  );

const MAX_ANSWER = 1500;

function problemText(error: unknown, t: Translate): string {
  if (!navigator.onLine) return t("code.needsConnection");
  if (error instanceof ApiError) return error.key ? t(error.key) : error.message;
  return t("error.connect");
}

function SelfReview({ items, t }: { items: string[]; t: Translate }) {
  return (
    <section className="code-panel" aria-labelledby="code-review">
      <h3 id="code-review">{t("code.selfReview")}</h3>
      <p>{t("code.selfReviewLead")}</p>
      <ul className="code-checklist">
        {items.map((item) => (
          <li key={item}>
            <label>
              <input type="checkbox" />
              <span>{item}</span>
            </label>
          </li>
        ))}
      </ul>
    </section>
  );
}

function Command({ label, text, t }: { label: string; text: string; t: Translate }) {
  const [copied, setCopied] = useState(false);
  const block = useRef<HTMLElement>(null);
  useEffect(() => {
    if (!copied) return;
    const timer = setTimeout(() => setCopied(false), 2000);
    return () => clearTimeout(timer);
  }, [copied]);
  const copy = async () => {
    try {
      await copyText(text);
      setCopied(true);
    } catch {
      // No clipboard access: select the command so the player can copy it.
      const node = block.current;
      if (node) getSelection()?.selectAllChildren(node);
    }
  };
  return (
    <div className="code-command">
      <div className="code-command-head">
        <span>{label}</span>
        <button className="btn btn-text" type="button" onClick={() => void copy()}>
          {copied ? t("code.copied") : t("code.copy")}
        </button>
      </div>
      <pre>
        <code ref={block}>{text}</code>
      </pre>
    </div>
  );
}

function Pads({ value, total }: { value: number; total: number }) {
  return (
    <span className="code-pads" aria-hidden="true">
      {Array.from({ length: total }, (_, index) => (
        // biome-ignore lint/suspicious/noArrayIndexKey: The pads are a fixed row.
        <span key={index} data-on={index < value ? "true" : "false"} />
      ))}
    </span>
  );
}

export default function PracticeApp({ problem, rubric, selfReview, levels }: PracticeProps) {
  const { t, locale } = useMessages();
  const online = useOnline();
  const [phase, setPhase] = useState<Phase>({ kind: "setup" });
  const [level, setLevel] = useState<Level>("mid");
  const [language, setLanguage] = useState<Language>("typescript");
  const [consent, setConsent] = useState(false);
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const [answers, setAnswers] = useState<Record<string, string>>({});
  const focusStep = useRef(false);
  const current = useRef(phase);
  current.current = phase;

  /** Go to a phase. Its heading then gets the focus. */
  const move = useCallback((next: Phase) => {
    focusStep.current = true;
    setError(null);
    setPhase(next);
  }, []);

  // A reload resumes the saved session of this problem.
  useEffect(() => {
    const saved = savedSession(problem.id);
    if (saved) setPhase(resumePhase(saved));
  }, [problem.id]);

  const step = stepOf(phase);
  /** The step heading takes the focus after a move, so a screen reader hears the change. */
  const stepHeading = (node: HTMLHeadingElement | null) => {
    if (!node || !focusStep.current) return;
    focusStep.current = false;
    node.focus();
  };

  // Read the session state while the server works: at once, then every few seconds while
  // the page is visible. A hidden tab reads again when it shows.
  const pollKey =
    polls(phase) && online && "session" in phase
      ? `${phase.kind}:${phase.session.sessionId}:${phase.kind === "upload" && phase.received}`
      : null;
  useEffect(() => {
    if (!pollKey) return;
    let stopped = false;
    let timer: ReturnType<typeof setTimeout> | undefined;
    const apply = (next: Phase) => {
      const now = current.current;
      if (next.kind === "feedback") saveSession(problem.id, next.session);
      if (next.kind === "stopped") saveSession(problem.id, null);
      const same =
        next.kind === now.kind &&
        (next.kind !== "upload" || (now.kind === "upload" && now.received === next.received));
      if (same) return;
      if (next.kind === "feedback") feedback("finish");
      else if (next.kind === "stopped") feedback("wrong");
      else feedback("message");
      move(next);
    };
    const tick = async () => {
      clearTimeout(timer);
      const now = current.current;
      if (!("session" in now)) return;
      if (!document.hidden) {
        try {
          const state = await readSession(now.session.sessionId);
          if (stopped) return;
          apply(phaseOf(state, now.session));
        } catch (failure) {
          if (stopped) return;
          if (failure instanceof ApiError && failure.status === 404)
            apply({ kind: "stopped", reason: "expired" });
        }
      }
      if (!stopped)
        timer = setTimeout(() => void tick(), now.kind === "upload" && !now.received ? 5000 : 3000);
    };
    const visible = () => {
      if (!document.hidden) void tick();
    };
    void tick();
    document.addEventListener("visibilitychange", visible);
    return () => {
      stopped = true;
      clearTimeout(timer);
      document.removeEventListener("visibilitychange", visible);
    };
  }, [pollKey, problem.id, move]);

  const start = async () => {
    setBusy(true);
    setError(null);
    try {
      const created = await createSession({ problemId: problem.id, level, language });
      const session: SavedSession = { ...created, level, language };
      saveSession(problem.id, session);
      move({ kind: "upload", session, received: false });
    } catch (failure) {
      if (isClosed(failure)) move({ kind: "stopped", reason: "closed" });
      else setError(problemText(failure, t));
    } finally {
      setBusy(false);
    }
  };

  const send = async (event: FormEvent, session: SavedSession, ids: string[]) => {
    event.preventDefault();
    setBusy(true);
    setError(null);
    try {
      await sendDebrief(
        session.sessionId,
        ids.map((id) => ({ id, answer: (answers[id] ?? "").trim() })),
      );
      move({ kind: "grading", session });
    } catch (failure) {
      if (isClosed(failure)) move({ kind: "stopped", reason: "closed" });
      else setError(problemText(failure, t));
    } finally {
      setBusy(false);
    }
  };

  const restart = () => {
    saveSession(problem.id, null);
    setAnswers({});
    setConsent(false);
    move({ kind: "setup" });
  };

  /** Deletes the session on the server (code, answers, feedback), then here. */
  const remove = async (session: SavedSession) => {
    setBusy(true);
    setError(null);
    try {
      await deleteSession(session.sessionId);
      restart();
    } catch (failure) {
      setError(problemText(failure, t));
    } finally {
      setBusy(false);
    }
  };

  const levelName = (value: Level) => t(`code.level.${value}`);
  const time = (value: string) => {
    const date = new Date(value);
    const sameDay = date.toDateString() === new Date().toDateString();
    return new Intl.DateTimeFormat(localeTags[locale], {
      ...(sameDay ? {} : { dateStyle: "medium" }),
      timeStyle: "short",
    }).format(date);
  };
  const number = STEPS.indexOf(step) + 1;
  const offlineReview = !online && ["setup", "how", "consent", "upload"].includes(phase.kind);

  return (
    <div className="code-wizard">
      <p className="read-meta">{t("code.stepOf", { number, total: STEPS.length })}</p>
      <h2 className="code-step-title" ref={stepHeading} tabIndex={-1}>
        {t(`code.step.${step}`)}
      </h2>

      {phase.kind === "setup" && (
        <form
          className="code-form"
          onSubmit={(event) => {
            event.preventDefault();
            move({ kind: "how" });
          }}
        >
          <label className="code-field">
            <span>{t("code.level")}</span>
            <select value={level} onChange={(event) => setLevel(event.target.value as Level)}>
              {LEVELS.map((value) => (
                <option key={value} value={value}>
                  {levelName(value)}
                </option>
              ))}
            </select>
            <small>{t("code.levelHelp")}</small>
          </label>
          <label className="code-field">
            <span>{t("code.language")}</span>
            <select
              value={language}
              onChange={(event) => setLanguage(event.target.value as Language)}
            >
              {LANGUAGES.map(([value, name]) => (
                <option key={value} value={value}>
                  {name ?? t("code.languageOther")}
                </option>
              ))}
            </select>
          </label>
          <p className="code-buttons">
            <button className="btn btn-primary" type="submit">
              {t("code.next")}
            </button>
          </p>
        </form>
      )}

      {phase.kind === "how" && (
        <>
          <ol className="code-how">
            <li>{t("code.how.code")}</li>
            <li>{t("code.how.upload")}</li>
            <li>{t("code.how.questions")}</li>
            <li>{t("code.how.feedback")}</li>
          </ol>
          <p className="code-buttons">
            <button
              className="btn btn-primary"
              type="button"
              onClick={() => move({ kind: "consent" })}
            >
              {t("code.next")}
            </button>
            <button className="btn btn-text" type="button" onClick={() => move({ kind: "setup" })}>
              {t("code.back")}
            </button>
          </p>
        </>
      )}

      {phase.kind === "consent" && (
        <>
          <label className="code-consent">
            <input
              type="checkbox"
              checked={consent}
              onChange={(event) => setConsent(event.target.checked)}
            />
            <span>{t("code.consent")}</span>
          </label>
          <p className="code-buttons">
            <button
              className="btn btn-primary"
              type="button"
              disabled={!consent || busy || !online}
              onClick={() => void start()}
            >
              {t("code.startSession")}
            </button>
            <button className="btn btn-text" type="button" onClick={() => move({ kind: "how" })}>
              {t("code.back")}
            </button>
          </p>
        </>
      )}

      {phase.kind === "upload" &&
        (() => {
          const commands = uploadCommands(location.origin, phase.session);
          return (
            <>
              <p>{t("code.runIn")}</p>
              <Command label={t("code.unix")} text={commands.unix} t={t} />
              <Command label={t("code.windows")} text={commands.windows} t={t} />
              <p className="code-note">
                {t("code.expires", { time: time(phase.session.expiresAt) })}
              </p>
              <p className="code-status" role="status">
                {!online
                  ? t("code.offline")
                  : t(phase.received ? "code.status.received" : "code.status.open")}
              </p>
            </>
          );
        })()}

      {phase.kind === "questions" && (
        <form
          className="code-form"
          onSubmit={(event) =>
            void send(
              event,
              phase.session,
              phase.questions.map((question) => question.id),
            )
          }
        >
          <p>{t("code.questionsLead")}</p>
          {phase.questions.map((question, index) => (
            <label className="code-field" key={question.id}>
              <span className="read-meta">{t("code.question", { number: index + 1 })}</span>
              <span className="code-question">{question.question}</span>
              <textarea
                rows={4}
                required
                maxLength={MAX_ANSWER}
                value={answers[question.id] ?? ""}
                onChange={(event) =>
                  setAnswers((all) => ({ ...all, [question.id]: event.target.value }))
                }
              />
            </label>
          ))}
          <p className="code-buttons">
            <button className="btn btn-primary" type="submit" disabled={busy || !online}>
              {t("code.sendAnswers")}
            </button>
          </p>
        </form>
      )}

      {phase.kind === "grading" && (
        <p className="code-status" role="status">
          {online ? t("code.status.grading") : t("code.offline")}
        </p>
      )}

      {phase.kind === "feedback" &&
        (() => {
          const { feedback, session, questions } = phase;
          const scores = new Map(feedback.rubric.map((row) => [row.id, row]));
          const rows = rubric.flatMap((line) => {
            const score = scores.get(line.id);
            return score ? [{ ...line, ...score }] : [];
          });
          const asked = new Map(questions.map((question) => [question.id, question.question]));
          return (
            <>
              <p className="code-verdict" data-verdict={feedback.verdict}>
                <Icon name={feedback.verdict === "below" ? "minus" : "pass"} />
                {t(`code.verdict.${feedback.verdict}`, { level: levelName(session.level) })}
              </p>
              <p className="code-note">{t("code.target", { level: levelName(session.level) })}</p>
              {feedback.summary && <p>{feedback.summary}</p>}
              {rows.length > 0 && (
                <div className="read-table read-stack code-rubric">
                  <table>
                    <caption>{t("code.rubric")}</caption>
                    <thead>
                      <tr>
                        <th scope="col">{t("code.colCriterion")}</th>
                        <th scope="col">{t("code.colScore")}</th>
                        <th scope="col">{t("code.colNote")}</th>
                      </tr>
                    </thead>
                    <tbody>
                      {rows.map((row) => (
                        <tr key={row.id}>
                          <td>{row.criterion}</td>
                          <td className="code-score" data-label={t("code.colScore")}>
                            <Pads value={row.score} total={4} />
                            <span className="tabular">{t("code.score", { score: row.score })}</span>
                          </td>
                          <td data-label={t("code.colNote")}>{row.note}</td>
                        </tr>
                      ))}
                    </tbody>
                  </table>
                </div>
              )}
              {(
                [
                  ["code.strengths", feedback.strengths],
                  ["code.improvements", feedback.improvements],
                ] as const
              ).map(([key, items]) =>
                items.length > 0 ? (
                  <section key={key} className="code-panel">
                    <h3>{t(key)}</h3>
                    <ul className="code-list">
                      {items.map((item) => (
                        <li key={item}>{item}</li>
                      ))}
                    </ul>
                  </section>
                ) : null,
              )}
              {feedback.debrief.length > 0 && (
                <section className="code-panel">
                  <h3>{t("code.answerNotes")}</h3>
                  <dl className="code-notes">
                    {feedback.debrief.map((note) => (
                      <div key={note.id}>
                        {asked.get(note.id) && <dt>{asked.get(note.id)}</dt>}
                        <dd>{note.note}</dd>
                      </div>
                    ))}
                  </dl>
                </section>
              )}
              {levels.length > 0 && (
                <section className="code-panel level-related">
                  <h3>{t("code.practiceBoard")}</h3>
                  <ul>
                    {levels.map((item) => (
                      <li key={item.href}>
                        <a href={item.href}>
                          <span className="level-related-title">{item.title}</span>
                          <span className="level-related-meta">{item.meta}</span>
                        </a>
                      </li>
                    ))}
                  </ul>
                </section>
              )}
            </>
          );
        })()}

      {"session" in phase && (
        <p className="code-buttons">
          {phase.kind === "feedback" && (
            <button className="btn btn-secondary" type="button" onClick={restart}>
              {t("code.again")}
            </button>
          )}
          <button
            className="btn btn-text"
            type="button"
            disabled={busy || !online}
            onClick={() => void remove(phase.session)}
          >
            {t("code.delete")}
          </button>
        </p>
      )}

      {phase.kind === "stopped" && (
        <>
          <p className="code-status" role="status">
            {t(
              phase.reason === "closed"
                ? "code.closed"
                : phase.reason === "expired"
                  ? "code.expired"
                  : "code.failed",
            )}
          </p>
          <p className="code-buttons">
            <button className="btn btn-secondary" type="button" onClick={restart}>
              {t("code.again")}
            </button>
          </p>
        </>
      )}

      {error && (
        <p className="code-error" role="alert">
          {error}
        </p>
      )}

      {(phase.kind === "stopped" || offlineReview) && <SelfReview items={selfReview} t={t} />}
    </div>
  );
}
