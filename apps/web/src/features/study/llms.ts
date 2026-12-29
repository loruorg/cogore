import { studyContent } from "./content";
import { studyPlain } from "./markup";
import { site } from "./seo";

/** Build only. The paths and lessons for `llms.txt`. */
export function studyLlmsSections(): string {
  const { paths, courses, lessons, tracks } = studyContent();
  const row = (title: string, path: string, text: string) =>
    `- [${title}](${site}${path}): ${studyPlain(text)}`;
  const lists = tracks.flatMap((track) => {
    const own = lessons.filter((lesson) => lesson.track === track.id);
    return own.length
      ? [
          `\n### ${track.title}\n\n${own
            .map((lesson) => row(lesson.title, `/lessons/${lesson.id}`, lesson.summary))
            .join("\n")}\n`,
        ]
      : [];
  });
  return `\n## Paths\n\n${paths
    .map((path) => row(path.title, `/paths/${path.id}`, path.summary))
    .join("\n")}\n\n## Courses\n\n${courses
    .map((course) => row(course.title, `/courses/${course.id}`, course.summary))
    .join("\n")}\n\n## Lessons\n${lists.join("")}`;
}
