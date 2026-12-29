import { drillById, drills } from "@cogore/study/drill";
import {
  type Card,
  type Entry,
  mistakes,
  type Progress,
  select,
  start,
} from "@cogore/study/session";
import { type Change, lessonStatus, readAnswers, studyOwner } from "../../state/study";
import { studyDb } from "../../state/study-db";
import { cardParts, ratingChanges } from "../../state/study-review";
import type { Exercise } from "../placement/QuestionForm";
import { readCardFile, readQuestionFile } from "../review/content";
import { loadReview, type ReviewData, sessionOf } from "../review/load";
import { currentPath } from "../study/path/current";

export interface Route {
  id: string;
  href?: string;
  modules: { id: string; lessons: string[] }[];
}
export interface Run {
  seed: string;
  entries: Entry[];
  progress: Progress;
  xp: number;
}
export interface Session {
  owner: string;
  key: string;
  review: ReviewData;
  due: Set<string>;
  run: Run;
  exercises: Exercise[];
  leave: string;
  next?: { title: string; href: string };
  mistakesOnly: boolean;
}
export const checkpoint = (key: string, run: Run | null): Change => ({
  kind: "local",
  key,
  value: run ?? {},
  deleted: !run,
});
const open = (id: string) => ["open", "reopened"].includes(lessonStatus(id));

/** Only references and counts go in the checkpoint. Read all markup from the lesson bank. */
export async function loadSession(paths: Route[]): Promise<Session> {
  const owner = studyOwner();
  const query = new URLSearchParams(location.search);
  const single = query.get("lesson");
  const moduleId = query.get("module");
  const pathId = query.get("path");
  const mistakesOnly = query.get("mode") === "mistakes";
  const key = mistakesOnly
    ? "practice:mistakes"
    : single
      ? `practice:lesson:${single}`
      : pathId
        ? `practice:path:${pathId}/${moduleId ?? ""}`
        : "practice:today";
  const [review, answers, row] = await Promise.all([
    loadReview(),
    readAnswers(),
    studyDb().then((db) => db.get(owner, "local", key)),
  ]);
  const { graph } = review;
  const saved = row && !row.deleted ? (row.value as Run) : undefined;
  const path =
    paths.find((p) => p.id === (pathId ?? currentPath())) ??
    (!pathId ? (paths.find((p) => p.id === "pretraining") ?? paths[0]) : undefined);
  const all =
    path?.modules.filter((m) => !moduleId || moduleId === m.id).flatMap((m) => m.lessons) ?? [];
  const current = all.find(open) ?? all[0];
  const lessons = single ? [single] : pathId ? all : current ? [current] : [];
  const daily = !single && !pathId && !mistakesOnly;
  const missed = daily || mistakesOnly ? mistakes(answers).slice(0, 20) : [];
  const queue = sessionOf(review);
  const due = daily
    ? [
        ...queue.learning.filter((item) => item.due <= Date.now()).map((i) => i.key),
        ...queue.queue,
      ].slice(0, 6)
    : [];
  const wanted = new Set([
    ...lessons,
    ...missed.concat(due).flatMap((id) => cardParts(id).lesson ?? []),
    ...(saved?.entries.flatMap((e) => [
      e.lesson,
      ...(e.pairs ?? []).flatMap((id) => cardParts(id).lesson ?? []),
    ]) ?? []),
  ]);
  const target = graph.lessons.filter((l) => wanted.has(l.id));
  const tracks = [...new Set(target.map((l) => l.track))];
  const [cards, questions] = await Promise.all([
    Promise.all(tracks.map((t) => readCardFile(t))),
    Promise.all(tracks.map((t) => readQuestionFile(t))),
  ]);
  const bank = new Map(
    questions.flatMap((file) => Object.entries(file)).filter(([id]) => wanted.has(id)),
  );
  const texts = new Map<string, Card>(
    cards
      .flatMap((file) => Object.entries(file).flatMap(([id, list]) => (wanted.has(id) ? list : [])))
      .map((c) => [c.key, c]),
  );
  for (const [key, row] of review.rows)
    if (row.own && !row.paused) texts.set(key, { key, note: key, front: "", back: "" });
  const seed = saved?.seed ?? String(crypto.getRandomValues(new Uint32Array(1))[0]);
  const entries =
    saved?.entries ??
    select(
      {
        questions: bank,
        difficulty: new Map(
          target.flatMap((lesson) =>
            lesson.questions.map(
              ([id, , level]) => [`question:${lesson.id}/${id}`, level] as const,
            ),
          ),
        ),
        cards: [...texts.values()],
        drills: drills.map((d) => ({
          id: d.id,
          lesson: d.lessons.find((id) => lessons.includes(id)) ?? d.lessons[0] ?? "",
        })),
      },
      { lessons, seed, due, missed, mistakesOnly },
    );
  const exercises: Exercise[] = entries.map((item) => {
    const { kind, id } = cardParts(item.key);
    if (kind === "drill") {
      const draw = drillById(id)?.generate(Number(seed));
      if (draw)
        return {
          kind: "number",
          id,
          draw,
          estimate: true,
          prompt: draw.prompt,
          why: "",
          answer: draw.answer,
          unit: draw.unit,
          tolerance: draw.tolerance,
        };
    }
    if (kind === "question") {
      const q = bank.get(item.lesson)?.find((q) => q.id === id.split("/")[1]);
      if (q) return { ...q, estimate: item.kind === "estimate" };
    }
    const card = texts.get(item.key);
    if (card) {
      if (item.pairs)
        return { id, kind: "match", pairs: item.pairs.map((k) => texts.get(k) as Card) };
      const content = { id, prompt: card.front, why: card.back };
      if (item.kind === "gap" && card.gap) return { ...content, kind: "gap", answer: card.gap };
      const own = review.rows.get(item.key)?.own;
      return { ...content, kind: "recall", ...(own ? { own } : {}) };
    }
    throw new Error("Missing practice exercise");
  });
  const next = graph.lessons.find((l) => l.id === (single ?? current));
  const leave =
    single && next ? `/lessons/${next.id}` : path ? (path.href ?? `/paths/${path.id}`) : "/paths";
  return {
    owner,
    key,
    review,
    due: new Set(due),
    mistakesOnly,
    leave,
    exercises,
    run: saved ?? { seed, entries, progress: start(entries.length), xp: 0 },
    ...(next ? { next: { title: next.title, href: `/lessons/${next.id}` } } : {}),
  };
}

export async function rating(session: Session, entry: Entry, right: boolean) {
  if (!session.due.has(entry.key)) return [];
  const { review } = session;
  const item = review.items.find((i) => i.key === entry.key);
  if (!item) return [];
  const now = Date.now();
  const grade = right ? 3 : 1;
  const schedule = review.scheduler.rate(item.key, item.schedule, grade, now);
  const track = review.graph.lessons.find((l) => l.id === item.lesson)?.track;
  return (await ratingChanges(item, grade, schedule, now, track)).changes;
}
