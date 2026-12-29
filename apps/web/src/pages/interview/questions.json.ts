import type { APIRoute } from "astro";
import { clipsFor } from "../../features/interview/clips";
import type { Spoken } from "../../features/interview/data";
import { interviewText } from "../../features/interview/questions";
import { studyContent } from "../../features/study/content";
import { studyInline } from "../../features/study/markup";

/** The spoken questions of all lessons, for the mixed round. It loads when a round starts. */
export const GET: APIRoute = () => {
  const questions: Spoken[] = studyContent().lessons.flatMap((lesson) =>
    lesson.interview.map((ask) => {
      const text = interviewText(lesson.id, ask);
      return {
        id: ask.id,
        clips: clipsFor(`${lesson.id}/${ask.id}`),
        lesson: lesson.id,
        title: lesson.title,
        track: lesson.track,
        level: ask.level,
        prompt: studyInline(text.prompt),
        strong: ask.strong.map(studyInline),
        weak: ask.weak.map(studyInline),
        followUps: text.followUps.map(studyInline),
      };
    }),
  );
  return new Response(JSON.stringify(questions), {
    headers: { "content-type": "application/json; charset=utf-8" },
  });
};
