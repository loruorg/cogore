import type { Lesson, Question } from "@cogore/study";
import type { QuestionView as View } from "@cogore/study/session";

/**
 * The study content that the browser reads: small JSON files under `/study/`, one per track,
 * with all text as finished HTML. The service worker keeps them for offline use.
 */
export interface GraphLesson extends Pick<Lesson, "id" | "title" | "track" | "depth" | "minutes"> {
  requires: string[];
  /** Id, kind and difficulty of each question: what the skip test needs to choose one. */
  questions: [string, Question["kind"], Question["difficulty"]][];
}
export interface CardPath {
  id: string;
  title: string;
  modules: { id: string; title: string; lessons: string[] }[];
}
export interface Graph {
  paths?: CardPath[];
  tracks: { id: string; title: string }[];
  /** In course order. */
  lessons: GraphLesson[];
}
export interface CardText {
  /** Part of the review key: `lesson:<lesson>/<card>`, with `.2` for a second gap. */
  key: string;
  /** Gaps of one sentence share a note. */
  note: string;
  gap?: string;
  source?: { front: string; back: string; why?: string };
  front: string;
  back: string;
}
/** Cards by lesson id. */
export type CardFile = Record<string, CardText[]>;

export type QuestionView = View & { source?: Question };
/** Questions by lesson id. */
export type QuestionFile = Record<string, QuestionView[]>;

const loaded = new Map<string, Promise<unknown>>();
function file<T>(path: string): Promise<T> {
  let value = loaded.get(path);
  if (!value) {
    value = fetch(path).then((response) => {
      if (!response.ok) throw new Error(`${path}: ${response.status}`);
      return response.json();
    });
    // A failed read can work the next time.
    value.catch(() => loaded.delete(path));
    loaded.set(path, value);
  }
  return value as Promise<T>;
}
export const readGraph = () => file<Graph>("/study/graph.json");
export const readCardFile = (track: string) => file<CardFile>(`/study/cards/${track}.json`);
export const readQuestionFile = (track: string) =>
  file<QuestionFile>(`/study/questions/${track}.json`);
