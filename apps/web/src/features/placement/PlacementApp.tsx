import { localeTags } from "@cogore/i18n";
import { stepOf } from "@cogore/study";
import {
  type Estimate,
  type Outcome,
  type Placement,
  startPlacement,
  type Verdict,
} from "@cogore/study/placement";
import type { ReactNode } from "react";
import { useCallback, useEffect, useMemo, useRef, useState } from "react";
import { feedback } from "../../lib/feedback";
import { type Translate, useMessages } from "../../lib/i18n";
import {
  lessonStatus,
  loadStudy,
  openLesson,
  progressOf,
  readAnswers,
  recordAnswer,
  saveRows,
  skipLessons,
  stepStatus,
  studyOwner,
} from "../../state/study";
import { studyDb } from "../../state/study-db";
import { useStudy } from "../../state/study-hooks";
import { type Graph, type QuestionView, readGraph, readQuestionFile } from "../review/content";
import { duration } from "../study/format";
import { PathPicture, type Trail } from "./PathPicture";
import { QuestionForm } from "./QuestionForm";
import {
  distances,
  placementLessons,
  questionRange,
  related,
  type SavedTest,
  type Scope,
  scopeOf,
  type TestPath,
  trailMessage,
} from "./scope";

/** The floating site header covers this much of the top. */
const headerHeight = 88;
const estimates: readonly Estimate[] = ["new", "some", "strong"];

const testRow = (scope: Scope, test: SavedTest | null) => ({
  kind: "local" as const,
  key: `placement:${scope.key}`,
  value: test ?? {},
  deleted: !test,
});
const saveTest = (scope: Scope, test: SavedTest | null) => saveRows([testRow(scope, test)]);
async function savedTest(scope: Scope): Promise<SavedTest | null> {
  const row = await (await studyDb()).get(studyOwner(), "local", `placement:${scope.key}`);
  return row && !row.deleted ? (row.value as SavedTest) : null;
}
const byId = (verdicts: readonly Verdict[]) => new Map(verdicts.map((entry) => [entry.id, entry]));

export default function PlacementApp({ path, children }: { path: TestPath; children?: ReactNode }) {
  const { t, locale } = useMessages();
  const study = useStudy();
  // The server has no query, so it draws the test of the whole path.
  const [scope, setScope] = useState(() => scopeOf(path, new URLSearchParams()));
  const [graph, setGraph] = useState<Graph | null>(null);
  const [failed, setFailed] = useState(false);
  const [test, setTest] = useState<SavedTest | null>(null);
  const [estimate, setEstimate] = useState<Estimate>();
  const [verdicts, setVerdicts] = useState<ReadonlyMap<string, Verdict>>(new Map());
  const [trail, setTrail] = useState<Trail>();
  const [question, setQuestion] = useState<{ lesson: string; view: QuestionView } | null>(null);
  const [answered, setAnswered] = useState(false);
  const [ready, setReady] = useState(false);
  const engine = useRef<Placement | null>(null);
  const heading = useRef<HTMLHeadingElement>(null);
  const side = useRef<HTMLDivElement>(null);
  const later = useRef<(() => void) | null>(null);
  /** The number of answers that the engine has read. */
  const [saving, setSaving] = useState(false);
  const [settled, setSettled] = useState(0);

  const lessons = useMemo(() => scope.modules.flatMap((module) => module.lessons), [scope]);
  const known = useMemo(() => new Set(test?.known ?? []), [test]);
  const number = (value: number) =>
    new Intl.NumberFormat(localeTags[locale], { maximumSignificantDigits: 6 }).format(value);

  const run = useCallback(async (saved: SavedTest, from: Graph, target: Scope) => {
    const inScope = new Set(target.modules.flatMap((m) => m.lessons.map((lesson) => lesson.id)));
    const all = placementLessons(from);
    const placement = startPlacement({
      lessons: all.filter((lesson) => inScope.has(lesson.id)),
      graph: all,
      seed: saved.seed,
      known: saved.known,
      seen: (await readAnswers()).map((answer) => `${answer.lesson}/${answer.question}`),
      ...(target.opening ? { opening: target.opening } : {}),
      ...(saved.estimate ? { estimate: saved.estimate } : {}),
    });
    for (const answer of saved.answers) placement.answer(answer);
    engine.current = placement;
    setVerdicts(byId(placement.verdicts()));
    return placement;
  }, []);

  const show = useCallback(async (next: Placement["next"], from: Graph) => {
    setAnswered(false);
    if (!next) {
      setQuestion(null);
      return;
    }
    const track = from.lessons.find((lesson) => lesson.id === next.lesson)?.track ?? "";
    const file = await readQuestionFile(track);
    const view = file[next.lesson]?.find((entry) => entry.id === next.question);
    if (!view) throw new Error(`No question ${next.lesson}/${next.question}`);
    setQuestion({ lesson: next.lesson, view });
  }, []);

  const load = useCallback(async () => {
    setFailed(false);
    try {
      const query = new URLSearchParams(location.search);
      const target = scopeOf(
        path,
        query,
        query.has("lesson") ? (await readGraph()).lessons : undefined,
      );
      setScope(target);
      if (!target.modules.length) return;
      const [from, saved] = await Promise.all([readGraph(), savedTest(target), loadStudy()]);
      setGraph(from);
      if (saved) {
        setSettled(saved.answers.length);
        setTest(saved);
        setVerdicts(new Map());
        if (saved.result) setVerdicts(byId(saved.result.skipped));
        else await show((await run(saved, from, target)).next, from);
      } else setTest(null);
      setReady(true);
      // The other question files of this test: it then goes on without a connection.
      const wanted = new Set(target.modules.flatMap((m) => m.lessons.map((lesson) => lesson.id)));
      for (const track of new Set(
        from.lessons.filter((lesson) => wanted.has(lesson.id)).map((lesson) => lesson.track),
      ))
        void readQuestionFile(track).catch(() => {});
    } catch {
      setFailed(true);
    }
  }, [path, run, show]);
  useEffect(() => void load(), [load]);

  const phase = !test ? "start" : test.result ? "result" : "question";
  const place = `${phase}:${question?.lesson}/${question?.view.id}`;
  const firstPlace = useRef<string | null>(null);
  // A new screen or question: the heading takes the focus, so a screen reader reads on.
  useEffect(() => {
    if (!ready) return;
    if (firstPlace.current !== null && firstPlace.current !== place) {
      heading.current?.focus({ preventScroll: true });
      scrollTo({ top: 0 });
    }
    firstPlace.current = place;
  }, [ready, place]);

  const begin = async () => {
    if (!graph) return;
    const saved: SavedTest = {
      seed: crypto.getRandomValues(new Uint32Array(1))[0] as number,
      known: lessons
        .map((lesson) => lesson.id)
        .filter((id) => ["done", "skipped"].includes(lessonStatus(id))),
      answers: [],
      ...(estimate ? { estimate } : {}),
    };
    try {
      await show((await run(saved, graph, scope)).next, graph);
      setTrail(undefined);
      setTest(saved);
      await saveTest(scope, saved);
    } catch {
      setFailed(true);
    }
  };

  const answer = (outcome: Outcome) => {
    const placement = engine.current;
    if (!placement || !question || !test || !graph) return;
    const entry = { lesson: question.lesson, question: question.view.id, outcome };
    const next = { ...test, answers: [...test.answers, entry] };
    setTest(next);
    setAnswered(true);
    let combo = 0;
    for (const a of [...next.answers].reverse()) {
      if (a.outcome !== "right") break;
      combo++;
    }
    feedback(outcome === "right" ? "right" : "wrong", { combo });
    setSaving(true);
    void recordAnswer(
      {
        lesson: entry.lesson,
        question: entry.question,
        correct: outcome === "right",
        source: "placement",
      },
      combo,
      [testRow(scope, next)],
    )
      .catch(() => setFailed(true))
      .finally(() => setSaving(false));
    // The reply paints first. The engine then needs some milliseconds.
    setTimeout(() => {
      placement.answer(entry);
      const after = byId(placement.verdicts());
      const right = outcome === "right";
      // A right answer speaks for what the lesson needs, a wrong one against what needs it.
      const reached = related(entry.lesson, graph.lessons, !right);
      const change = () => {
        setTrail(moved);
        setVerdicts(after);
      };
      const moved: Trail = {
        from: entry.lesson,
        to: [...reached].filter((id) => {
          const step = (after.get(id)?.chance ?? 0) - (verdicts.get(id)?.chance ?? 0);
          return right ? step > 0.03 : step < -0.03;
        }),
        distance: distances(entry.lesson, graph.lessons),
        right,
      };
      // On a phone the picture can be above the screen. It then changes with the next
      // question, when the learner sees it.
      const bottom = side.current?.getBoundingClientRect().bottom ?? 0;
      if (scope.kind === "lesson" || bottom > headerHeight) change();
      else later.current = change;
      setSettled(next.answers.length);
    }, 30);
  };

  const finish = async () => {
    const placement = engine.current;
    if (!test || !placement) return;
    const skipped = placement.verdicts().filter((entry) => entry.verdict === "skip");
    const done = { ...test, result: { skipped, tested: lessons.length - known.size } };
    await skipLessons(
      skipped.map(({ id, reason }) => ({ id, reason: reason ?? { kind: "self" as const } })),
    );
    await saveTest(scope, done);
    feedback("finish");
    setTrail(undefined);
    setTest(done);
  };
  const advance = async () => {
    const next = engine.current?.next;
    if (!graph || !next) return finish().catch(() => setFailed(true));
    try {
      setTrail(undefined);
      await show(next, graph);
      if (later.current) setTimeout(later.current, 250);
      later.current = null;
    } catch {
      setFailed(true);
    }
  };
  const again = async () => {
    await saveTest(scope, null);
    engine.current = null;
    setVerdicts(new Map());
    setTrail(undefined);
    setQuestion(null);
    setTest(null);
  };

  if (failed)
    return (
      <div className="placement-solo">
        <h1 className="placement-title">{t("placement.failed")}</h1>
        <p className="placement-lead">{t("placement.failedLead")}</p>
        <button className="btn btn-primary btn-lg" type="button" onClick={() => void load()}>
          {t("placement.retry")}
        </button>
      </div>
    );

  if (!lessons.length)
    return (
      <div className="placement-solo">
        {children}
        <h1 className="placement-title">{scope.title}</h1>
        <p className="placement-lead">{t("placement.noQuestions")}</p>
        <a
          className="btn btn-primary btn-lg"
          href={`/${path.course ? "courses" : "paths"}/${path.id}`}
        >
          {t(path.course ? "courses.open" : "placement.toPath")}
        </a>
      </div>
    );
  const picture = scope.kind !== "lesson" && (
    <PathPicture
      scope={scope}
      verdicts={verdicts}
      known={phase === "start" ? startKnown(lessons, study.ready) : known}
      status={lessonStatus}
      current={phase === "question" ? question?.lesson : undefined}
      trail={trail}
      ended={phase === "result"}
      t={t}
    />
  );

  if (phase === "result" && test?.result)
    return (
      <Result
        path={path}
        scope={scope}
        test={test}
        picture={picture}
        heading={heading}
        onAgain={() => void again()}
        t={t}
      />
    );

  if (phase === "question")
    return (
      <div className="placement" data-phase="question" data-solo={scope.kind === "lesson"}>
        <div className="placement-side" ref={side}>
          {picture}
          <p className="placement-now" aria-live="polite">
            {trail ? trailText(trail, graph, t) : null}
          </p>
        </div>
        <div className="placement-main">
          <h1 className="placement-step" ref={heading} tabIndex={-1}>
            {t("placement.question", { number: (test?.answers.length ?? 0) + (answered ? 0 : 1) })}
          </h1>
          {question ? (
            <QuestionForm
              key={`${question.lesson}/${question.view.id}`}
              question={question.view}
              next={t(
                answered && !hasNext(engine.current, test) ? "placement.see" : "placement.next",
              )}
              busy={saving || (answered && settled !== test?.answers.length)}
              onAnswer={answer}
              onNext={() => void advance()}
              t={t}
              number={number}
            />
          ) : (
            <button className="btn btn-primary btn-lg" type="button" onClick={() => void finish()}>
              {t("placement.see")}
            </button>
          )}
          {question && !!test?.answers.length && (
            <p className="placement-leave">
              <button
                className="btn btn-text"
                type="button"
                disabled={saving || (answered && settled !== test.answers.length)}
                onClick={() => void finish().catch(() => setFailed(true))}
              >
                {t("placement.stop")}
              </button>
              <span>{t("placement.saved")}</span>
            </p>
          )}
        </div>
      </div>
    );

  const left = lessons.filter((lesson) => !startKnown(lessons, study.ready).has(lesson.id)).length;
  const range = questionRange(Math.max(1, left));
  return (
    <div className="placement" data-phase="start" data-solo={scope.kind === "lesson"}>
      <div className="placement-main">
        <h1 className="placement-title" ref={heading} tabIndex={-1}>
          {scope.kind === "entry"
            ? t("paths.entry")
            : t(scope.kind === "path" ? "placement.title" : "placement.titleOne", {
                name: scope.title,
              })}
        </h1>
        {left ? (
          <>
            <p className="placement-lead">{t("placement.rule")}</p>
            <fieldset className="placement-estimate">
              <legend>{t("placement.estimate")}</legend>
              <div>
                {estimates.map((value) => (
                  <label key={value}>
                    <input
                      type="radio"
                      name="estimate"
                      checked={estimate === value}
                      onChange={() => setEstimate(value)}
                    />
                    <span>{t(`placement.estimate.${value}`)}</span>
                  </label>
                ))}
              </div>
            </fieldset>
            <div className="placement-actions placement-js">
              <button
                className="btn btn-primary btn-lg"
                type="button"
                disabled={!ready}
                onClick={() => void begin()}
              >
                {t("placement.start")}
              </button>
              <span>{t("placement.length", { from: range.from, to: range.to })}</span>
            </div>
          </>
        ) : (
          <>
            {children}
            <p className="placement-lead">{t("placement.nothingLeft")}</p>
            <div className="placement-actions">
              <a
                className="btn btn-primary btn-lg"
                href={`/${path.course ? "courses" : "paths"}/${path.id}`}
              >
                {t(path.course ? "courses.open" : "placement.toPath")}
              </a>
            </div>
          </>
        )}
      </div>
      {picture && <div className="placement-side">{picture}</div>}
    </div>
  );
}

/** Before the start: the lessons that the learner has finished or skipped. */
function startKnown(lessons: Scope["modules"][number]["lessons"], ready: boolean) {
  return new Set(
    ready
      ? lessons
          .map((lesson) => lesson.id)
          .filter((id) => ["done", "skipped"].includes(lessonStatus(id)))
      : [],
  );
}
/** The engine answers a moment after the page, so an equal count means it is up to date. */
const hasNext = (placement: Placement | null, test: SavedTest | null) =>
  !placement || placement.asked !== test?.answers.length || placement.next !== null;

function trailText(trail: Trail, graph: Graph | null, t: Translate): string {
  const title = (id: string) => graph?.lessons.find((lesson) => lesson.id === id)?.title ?? id;
  const count = trail.to.length;
  return t(trailMessage(trail.right, count), {
    lesson: title(trail.from),
    count,
  });
}

interface ResultProps {
  path: TestPath;
  scope: Scope;
  test: SavedTest;
  picture: React.ReactNode;
  heading: React.RefObject<HTMLHeadingElement | null>;
  onAgain(): void;
  t: Translate;
}
function Result({ path, scope, test, picture, heading, onAgain, t }: ResultProps) {
  const lessons = scope.modules.flatMap((module) => module.lessons);
  const title = new Map(
    path.modules.flatMap((module) => module.steps.map((step) => [step.id, step.title] as const)),
  );
  for (const lesson of lessons) title.set(lesson.id, lesson.title);
  const steps = new Map<string, TestPath["modules"][number]["steps"][number]>(
    path.modules.flatMap((module) =>
      module.steps.map((step) => [`${step.kind}:${step.id}`, step] as const),
    ),
  );
  const progress = progressOf(
    {
      id: path.id,
      modules: path.modules.map((module) => ({
        id: module.id,
        steps: module.steps.map((step) => stepOf(step)),
      })),
    },
    (step) => steps.get(Object.entries(step)[0]?.join(":") ?? "")?.minutes ?? 0,
  );
  const first = progress.next && steps.get(Object.entries(progress.next.step)[0]?.join(":") ?? "");
  // After the test of a module or a lesson, go on there.
  const module = scope.kind === "path" ? undefined : scope.modules[0]?.id;
  const near = path.modules
    .find((entry) => entry.id === module)
    ?.steps.find((step) => ["open", "reopened"].includes(stepStatus(stepOf(step))));
  const missed = new Set(
    test.answers.filter((answer) => answer.outcome !== "right").map((answer) => answer.lesson),
  );
  const review =
    scope.kind === "entry"
      ? lessons.filter(
          ({ id }) => missed.has(id) && ["open", "reopened"].includes(lessonStatus(id)),
        )
      : [];
  const next = scope.kind === "entry" ? (review[0] ?? first) : (near ?? first);
  // The learner can take a skip back here, so the list follows the live state.
  const skipped = (test.result?.skipped ?? []).filter(
    (entry) => lessonStatus(entry.id) === "skipped",
  );
  const tested = test.result?.tested ?? lessons.length;
  const reason = ({ reason }: Verdict) => {
    if (reason?.kind === "answers")
      return t("placement.byAnswers", { right: reason.right, asked: reason.asked });
    if (reason?.kind === "needed-by")
      return t("placement.byLessons", {
        lessons: reason.lessons
          .slice(0, 2)
          .map((id) => title.get(id) ?? id)
          .join(", "),
      });
    return "";
  };
  return (
    <div className="placement" data-phase="result" data-solo={scope.kind === "lesson"}>
      <div className="placement-main">
        <h1 className="placement-title" ref={heading} tabIndex={-1}>
          {review.length
            ? t("review.title")
            : scope.kind === "lesson" || tested === 1
              ? t(skipped.length ? "placement.lessonSkipped" : "placement.lessonOpen")
              : skipped.length
                ? t("placement.result", { skipped: skipped.length, total: tested })
                : t("placement.resultNone")}
        </h1>
        <p className="placement-lead">
          {review.length
            ? t("paths.entryReview")
            : next
              ? t(
                  skipped.length || scope.kind !== "path"
                    ? "placement.resultLead"
                    : "placement.resultNoneLead",
                  {
                    time: duration(progress.minutesLeft, t),
                  },
                )
              : t(path.course ? "courses.complete" : "placement.resultDone")}
        </p>
        <div className="placement-actions">
          <a
            className="btn btn-primary btn-lg"
            href={next ? next.href : `/${path.course ? "courses" : "paths"}/${path.id}`}
          >
            <span className="placement-go">
              {review.length
                ? review[0]?.title
                : next
                  ? t("placement.go", { title: next.title })
                  : t(path.course ? "courses.open" : "placement.toPath")}
            </span>
          </a>
          {review.length > 0 && (
            <a className="btn btn-text" href={`/paths/${path.id}`}>
              {t("placement.toPath")}
            </a>
          )}
          <button className="btn btn-text" type="button" onClick={onAgain}>
            {t("placement.again")}
          </button>
        </div>
      </div>
      {picture && <div className="placement-side">{picture}</div>}
      {review.length > 1 && (
        <section className="placement-list" aria-labelledby="placement-review">
          <h2 id="placement-review">{t("paths.entry")}</h2>
          <ul>
            {review.slice(1).map(({ id, title, href }) => (
              <li key={id}>
                <a className="btn btn-text" href={href}>
                  {title}
                </a>
              </li>
            ))}
          </ul>
        </section>
      )}
      {skipped.length > 0 && (
        <section className="placement-list" aria-labelledby="placement-skipped">
          <h2 id="placement-skipped">
            {t(scope.kind === "lesson" ? "placement.skippedOne" : "placement.skippedTitle")}
          </h2>
          <p>{t("placement.skippedLead")}</p>
          <ul>
            {skipped.map((entry) => (
              <li key={entry.id}>
                <span>
                  <strong>{title.get(entry.id) ?? entry.id}</strong>
                  <span>{reason(entry)}</span>
                </span>
                <button
                  className="btn btn-text"
                  type="button"
                  aria-label={t("placement.takeBackName", { title: title.get(entry.id) ?? "" })}
                  onClick={() => void openLesson(entry.id)}
                >
                  {t("placement.takeBack")}
                </button>
              </li>
            ))}
          </ul>
        </section>
      )}
    </div>
  );
}
