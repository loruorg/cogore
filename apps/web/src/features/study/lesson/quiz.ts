import { type Change, studyOwner } from "../../../state/study";
import { studyDb } from "../../../state/study-db";

export interface QuizProgress {
  index: number;
  right: number;
  combo: number;
  paced?: boolean;
}
export const beginning: QuizProgress = { index: 0, right: 0, combo: 0, paced: true };
export const quizRow = (lesson: string, progress: QuizProgress | null): Change => ({
  kind: "local",
  key: `quiz:${lesson}`,
  value: progress ?? {},
  deleted: !progress,
});
export async function resumeQuiz(lesson: string, count: number) {
  const row = await (await studyDb()).get(studyOwner(), "local", quizRow(lesson, null).key);
  const progress = row && !row.deleted ? (row.value as QuizProgress) : beginning;
  return progress.index <= count ? progress : beginning;
}
