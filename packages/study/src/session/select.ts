import { type QuestionView, shuffle } from "./grade.ts";
import { pace } from "./pace.ts";

export interface Card {
  key: string;
  note: string;
  front: string;
  back: string;
  gap?: string;
}
export interface Entry {
  key: string;
  lesson: string;
  kind: QuestionView["kind"] | "estimate" | "gap" | "recall" | "match";
  pairs?: string[];
}
export interface Bank {
  questions: ReadonlyMap<string, readonly QuestionView[]>;
  difficulty?: ReadonlyMap<string, number>;
  cards: readonly Card[];
  drills: readonly { id: string; lesson: string }[];
}
interface Logged {
  lesson: string;
  question: string;
  source: string;
  correct: boolean;
  at: string;
}
export function mistakes(answers: readonly Logged[]): string[] {
  const latest = new Map<string, boolean>();
  for (const a of [...answers].sort((a, b) => b.at.localeCompare(a.at))) {
    if (a.source === "interview") continue;
    const key =
      a.source === "drill"
        ? `drill:${a.question}`
        : a.source === "review"
          ? a.question
          : `question:${a.lesson}/${a.question}`;
    if (!latest.has(key)) latest.set(key, a.correct);
  }
  return [...latest].flatMap(([id, right]) => (right ? [] : [id]));
}

const short = (s: string) => s.replace(/<[^>]+>/gu, "").length <= 78 && !s.includes("<table");
const basic = (c: Card) =>
  !c.front.includes("review-gap") && !c.front.includes("<menclose") && !c.gap;
const lessonOf = (key: string) => key.slice(key.indexOf(":") + 1).split("/")[0] ?? "";
const mixed = <T>(list: readonly T[], seed: string) =>
  shuffle(list.length, seed).map((i) => list[i] as T);

export interface Selection {
  seed: string;
  due: readonly string[];
  missed: readonly string[];
  lessons: readonly string[];
  mistakesOnly: boolean;
}

export function select(bank: Bank, scope: Selection): Entry[] {
  const count = 10;
  const all = new Map<string, Entry>();
  const pool: Entry[] = [];
  const figures = new Map<string, string>();
  const style = (item: Entry) => figures.get(item.key) ?? item.kind;
  const difficulty = (entry: Entry) =>
    bank.difficulty?.get(entry.key) ?? (entry.kind === "recall" || entry.kind === "gap" ? 1 : 2);
  const wanted = new Set(scope.lessons);
  const priority = new Set([...scope.due, ...scope.missed]);
  const add = (item: Entry, regular: boolean) => {
    all.set(item.key, item);
    if (regular) pool.push(item);
  };
  for (const [lesson, questions] of bank.questions) {
    let numbers = 0;
    for (const q of mixed(questions, scope.seed + lesson)) {
      const key = `question:${lesson}/${q.id}`;
      if ((q.kind === "number" || q.kind === "choice") && q.figure) figures.set(key, q.figure.kind);
      const kind = q.kind === "number" && !q.figure && numbers++ % 2 === 0 ? "estimate" : q.kind;
      add({ key, lesson, kind }, wanted.has(lesson));
    }
  }
  for (const { id, lesson } of bank.drills)
    add({ key: `drill:${id}`, lesson, kind: "estimate" }, wanted.has(lesson));
  const cards = mixed(bank.cards, scope.seed);
  const shortCards: Card[] = [];
  const used = new Set<string>();
  for (const card of cards) {
    const lesson = card.key.startsWith("own:") ? "" : lessonOf(card.key);
    const entry: Entry = { key: card.key, lesson, kind: card.gap ? "gap" : "recall" };
    add(entry, false);
    if (!wanted.has(lesson) || used.has(card.note) || priority.has(card.key)) continue;
    used.add(card.note);
    if (
      basic(card) &&
      short(card.front) &&
      short(card.back) &&
      shortCards.length < 3 &&
      shortCards.every((c) => c.front !== card.front && c.back !== card.back)
    )
      shortCards.push(card);
    else pool.push(entry);
  }
  if (shortCards.length >= 2 && shortCards[0]) {
    const key = shortCards[0].key;
    pool.push({ key, lesson: lessonOf(key), kind: "match", pairs: shortCards.map((c) => c.key) });
  } else if (shortCards[0]) pool.push(all.get(shortCards[0].key) as Entry);
  const chosen = new Map<string, Entry>();
  const take = (keys: readonly string[], limit: number) => {
    for (const key of keys) {
      if (limit <= 0 || chosen.size >= count) break;
      const entry = all.get(key);
      if (!entry || chosen.has(key)) continue;
      chosen.set(key, entry);
      limit--;
    }
  };
  take(scope.missed, scope.mistakesOnly ? count : 3);
  if (!scope.mistakesOnly) {
    take(scope.due, 3);
    const options = mixed(pool, scope.seed);
    // Keep room for both ends of the difficulty range, even when many items look alike.
    for (const level of [1, 3]) {
      if ([...chosen.values()].some((item) => difficulty(item) === level)) continue;
      const candidate = options.find((item) => difficulty(item) === level);
      if (candidate) take([candidate.key], 1);
    }
    const seen = new Set([...chosen.values()].map(style));
    const drill = options.find((item) => item.key.startsWith("drill:"));
    if (drill) options.unshift(drill);
    const first = options.filter(
      (item) => !chosen.has(item.key) && !seen.has(style(item)) && seen.add(style(item)),
    );
    for (const entry of [...first, ...options]) {
      if (chosen.size >= count) break;
      if (chosen.has(entry.key)) continue;
      chosen.set(entry.key, entry);
    }
    take([...scope.missed, ...scope.due], count);
  }
  return pace([...chosen.values()], (entry) => ({
    kind: style(entry),
    difficulty: difficulty(entry),
  }));
}
