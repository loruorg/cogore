import type { Question } from "@cogore/study";
import { studyContent } from "../study/content";
import { calculation } from "../study/lesson/calculation";
import { studyHtml, studyInline } from "../study/markup";
import { cardTexts } from "./cloze";
import type { CardFile, Graph, QuestionFile, QuestionView } from "./content";

/** Build only: the files under `/study/`. */
export function graphFile(): Graph {
  const { tracks, lessons, paths, courses } = studyContent();
  const used = new Set(lessons.map((lesson) => lesson.track));
  return {
    paths: [...paths, ...courses]
      .map(({ id, title, modules }) => ({
        id,
        title,
        modules: modules
          .map(({ id, title, steps }) => ({
            id,
            title,
            lessons: steps.filter((step) => step.kind === "lesson").map((step) => step.id),
          }))
          .filter((module) => module.lessons.length),
      }))
      .filter((path) => path.modules.length),
    tracks: tracks.filter(({ id }) => used.has(id)).map(({ id, title }) => ({ id, title })),
    lessons: lessons.map(({ id, title, track, depth, minutes, requires, questions }) => ({
      id,
      title,
      track,
      depth,
      minutes,
      requires,
      questions: questions.map((item) => [item.id, item.kind, item.difficulty]),
    })),
  };
}
const inTrack = (track: string) =>
  studyContent().lessons.filter((lesson) => lesson.track === track);
export const cardFile = (track: string): CardFile =>
  Object.fromEntries(
    inTrack(track).map(({ id, cards }) => [id, cards.flatMap((card) => cardTexts(id, card))]),
  );
export const questionFile = (track: string): QuestionFile =>
  Object.fromEntries(
    inTrack(track).map(({ id, questions }) => [
      id,
      questions.map((source) => ({ ...questionView(source), source })),
    ]),
  );

export function questionView(question: Question): QuestionView {
  const base = {
    id: question.id,
    prompt: studyHtml(question.prompt),
    why: studyHtml(question.why),
  };
  switch (question.kind) {
    case "choice":
      return {
        ...base,
        kind: "choice",
        ...(question.figure && { figure: question.figure }),
        choices: question.choices.map(studyInline),
        answer: question.answer,
      };
    case "multi":
      return {
        ...base,
        kind: "multi",
        choices: question.choices.map(studyInline),
        answers: question.answers,
      };
    case "number":
      return {
        ...base,
        kind: "number",
        ...(question.figure && { figure: question.figure }),
        answer: question.answer,
        unit: question.unit ?? "",
        tolerance: question.tolerance,
        calculation: calculation(question.check, question.unit),
      };
    case "order":
      return { ...base, kind: "order", items: question.items.map(studyInline) };
  }
}
