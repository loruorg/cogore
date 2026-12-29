import { type Note, plain } from "@cogore/study/exchange";
import { splitGaps } from "@cogore/study/review";
import { shuffle } from "@cogore/study/session";
import type { Translate } from "../../../lib/i18n";
import { readReviewLog } from "../../../state/study-review";
import { type CardText, type GraphLesson, readCardFile } from "../content";
import type { Face, ReviewData } from "../load";

export const scopes = ["all", "own", "missed", "lesson", "module", "path"] as const;
export interface Selection {
  scope: (typeof scopes)[number];
  lesson: string;
  module: string;
  path: string;
}
function text(card: CardText) {
  return card.source ?? { front: plain(card.front), back: plain(card.back) };
}

function sides(face: Face) {
  if (face.kind === "html") return text(face);
  if (face.kind === "own") {
    const parts = splitGaps(face.card.front);
    const hidden = parts.some((p) => p.hidden);
    return {
      front: parts.map((p) => (p.hidden ? "[…]" : p.text)).join(""),
      back: hidden ? parts.map((p) => p.text).join("") : face.card.back,
      why: hidden ? face.card.back : "",
      images: face.imported?.images ?? [],
    };
  }
  if (face.kind === "drill") {
    const { prompt, given, answer, unit, steps } = face.draw;
    return {
      front: [prompt, ...given.map((g) => `${g.label} = ${g.value} ${g.unit}`.trim())].join("\n"),
      back: `${answer} ${unit}`.trim(),
      why: steps.join("\n"),
    };
  }
  const q = face.question.source ?? face.question;
  const clean = (s: string) => (face.question.source ? s : plain(s));
  const options =
    q.kind === "number"
      ? []
      : q.kind === "order"
        ? shuffle(q.items.length, q.id).map((index) => q.items[index] ?? "")
        : q.choices;
  const answer =
    q.kind === "number"
      ? [`${q.answer} ${q.unit ?? ""}`.trim()]
      : q.kind === "order"
        ? q.items
        : (q.kind === "multi" ? q.answers : [q.answer]).map((index) => q.choices[index] ?? "");
  return {
    front: [q.prompt, ...options].map(clean).join("\n"),
    back: answer.map(clean).join("\n"),
    why: clean(q.why),
  };
}

export async function collect(
  data: ReviewData,
  selection: Selection,
  t: Translate,
): Promise<Note[]> {
  const { scope } = selection;
  const { lessons, tracks, paths = [] } = data.graph;
  const path = paths.find((p) => p.id === selection.path);
  const base = (lesson: GraphLesson) => {
    const track = tracks.find((track) => track.id === lesson.track);
    const group = scope === "module" || scope === "path" ? path : track;
    return {
      lesson: lesson.id,
      deck: [group?.title ?? "Cogore", lesson.title],
      tags: [lesson.track, lesson.id, ...(group ? [group.id] : [])],
    };
  };
  if (scope === "lesson" || scope === "module" || scope === "path") {
    const wanted = new Set(
      scope === "lesson"
        ? [selection.lesson]
        : path?.modules
            .filter((m) => scope === "path" || m.id === selection.module)
            .flatMap((m) => m.lessons),
    );
    const selected = lessons.filter((l) => wanted.has(l.id));
    const files = await Promise.all(selected.map((l) => readCardFile(l.track)));
    return selected.flatMap((lesson, i) =>
      (files[i]?.[lesson.id] ?? []).map((card) => ({
        key: card.key,
        ...base(lesson),
        ...text(card),
      })),
    );
  }
  const missed = new Set(
    scope === "missed"
      ? (await readReviewLog()).filter((entry) => entry.grade === 1).map((entry) => entry.card)
      : [],
  );
  const index = new Map(lessons.map((l) => [l.id, l]));
  return data.items.flatMap((item) => {
    const face = data.faceOf(item);
    if (!face || (scope === "own" && face.kind !== "own")) return [];
    if (
      scope === "missed" &&
      face.kind !== "question" &&
      !missed.has(item.key) &&
      !(item.schedule?.lapses || item.schedule?.phase === "relearning")
    )
      return [];
    const lesson = item.lesson && index.get(item.lesson);
    const meta = lesson
      ? base(lesson)
      : {
          deck: [face.kind === "drill" ? face.title : t("review.view.cards")],
          tags: [face.kind, ...(face.kind === "own" ? (face.imported?.tags ?? []) : [])],
        };
    return [{ key: item.key, ...meta, ...sides(face) }];
  });
}
