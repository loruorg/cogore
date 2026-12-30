import { markdownUrl } from "../../components/seo/metadata";
import { studyContent } from "./content";
import { studyPlain } from "./markup";

/** Build only. The paths and courses for `llms.txt`. The lessons are in /lessons.md. */
export function studyLlmsSections(): string {
  const { paths, courses } = studyContent();
  const list = (folder: string, rows: readonly { id: string; title: string; summary: string }[]) =>
    rows
      .map(
        ({ id, title, summary }) =>
          `- [${title}](${markdownUrl(`/${folder}/${id}`)}): ${studyPlain(summary)}`,
      )
      .join("\n");
  return `\n## Paths\n\n${list("paths", paths)}\n\n## Courses\n\n${list("courses", courses)}\n`;
}
