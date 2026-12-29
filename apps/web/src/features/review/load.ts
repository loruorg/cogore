import type { Draw } from "@cogore/study/drill";
import {
  buildSession,
  createScheduler,
  type OwnCard,
  type ReviewItem,
  type Scheduler,
  type Session,
  spread,
} from "@cogore/study/review";
import { freshDraw } from "@cogore/study/session";
import { loadStudy, studySnapshot } from "../../state/study";
import {
  type CardRow,
  cardParts,
  type ReviewSettings,
  readCards,
  readReviewSettings,
  reviewItems,
} from "../../state/study-review";
import { missedSeeds } from "../drills/history";
import {
  type CardText,
  type Graph,
  type QuestionView,
  readCardFile,
  readGraph,
  readQuestionFile,
} from "./content";

/** What a card shows. */
export type Face =
  | ({ kind: "html" } & CardText)
  | { kind: "question"; question: QuestionView }
  | { kind: "drill"; title: string; draw: Draw }
  | { kind: "own"; card: OwnCard; imported?: CardRow["imported"] };

export interface ReviewData {
  graph: Graph;
  items: ReviewItem[];
  rows: Map<string, CardRow>;
  settings: ReviewSettings;
  scheduler: Scheduler;
  /** Undefined when the content of the card is gone. */
  faceOf(item: ReviewItem): Face | undefined;
  /** The text of a track did not load: its cards are not in `items`. */
  missing: boolean;
}

/** The cards of now. `bonus` raises the limit of new cards for one session. */
export function sessionOf(data: ReviewData, bonus = 0, now = Date.now()): Session {
  return buildSession(data.items, {
    now,
    newPerDay: data.settings.newPerDay + bonus,
    recall: (schedule) => data.scheduler.recall(schedule, now),
  });
}

export async function loadReview(): Promise<ReviewData> {
  const [graph, rows, settings] = await Promise.all([
    readGraph(),
    readCards(),
    readReviewSettings(),
    loadStudy(),
  ]);
  const { lessons: states } = studySnapshot();
  const keys = [...rows.keys()].map(cardParts);
  const asked = new Set(
    keys.flatMap(({ kind, lesson }) => (kind === "question" && lesson ? [lesson] : [])),
  );
  const lessons = graph.lessons.filter(({ id }) => states.has(id) || asked.has(id));
  let missing = false;
  const read = async <T extends object>(
    tracks: Iterable<string>,
    file: (id: string) => Promise<T>,
  ) =>
    Object.assign(
      {},
      ...(await Promise.all(
        [...new Set(tracks)].map((id) =>
          file(id).catch(() => {
            missing = true;
            return {};
          }),
        ),
      )),
    ) as T;
  const drillIds = keys.filter(({ kind }) => kind === "drill").map(({ id }) => id);
  const [cards, questions, scheduler, drills, seeds] = await Promise.all([
    read(
      lessons.filter(({ id }) => states.has(id)).map((lesson) => lesson.track),
      readCardFile,
    ),
    read(
      lessons.filter(({ id }) => asked.has(id)).map((lesson) => lesson.track),
      readQuestionFile,
    ),
    createScheduler(settings.retention),
    drillIds.length ? import("@cogore/study/drill") : undefined,
    missedSeeds(drillIds),
  ]);

  const texts = new Map<string, CardText>(
    Object.values(cards)
      .flat()
      .map((card) => [card.key, card]),
  );
  const faceOf = (item: ReviewItem): Face | undefined => {
    const { kind, id, lesson } = cardParts(item.key);
    if (kind === "own") {
      const card = rows.get(item.key)?.own;
      return card && { kind, card, imported: rows.get(item.key)?.imported };
    }
    if (kind === "drill") {
      const drill = drills?.drillById(id);
      // Each repetition draws new numbers. A reload shows the same ones.
      const seed = Math.floor(spread(`${item.key}:${item.schedule?.reps ?? 0}`) * 2 ** 31);
      return drill && { kind, title: drill.title, draw: freshDraw(drill, seed, seeds.get(id)) };
    }
    if (kind === "question") {
      const question = questions[lesson ?? ""]?.find((entry) => entry.id === id.split("/")[1]);
      return question && { kind, question };
    }
    const text = texts.get(item.key);
    return text && { kind: "html", ...text };
  };
  const items = reviewItems(
    lessons.map(({ id }) => ({ id, cards: cards[id] ?? [] })),
    rows,
  );
  return {
    graph,
    rows,
    settings,
    scheduler,
    faceOf,
    missing,
    items: items.filter((item) => faceOf(item)),
  };
}
