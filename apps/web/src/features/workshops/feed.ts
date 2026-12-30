import { studyContent } from "../study/content";
import { site } from "../study/seo";

/** The notebook of a workshop in Google Colab. `tools/notebooks.mjs` writes the file. */
export const notebook = (id: string) =>
  `https://colab.research.google.com/github/loruorg/cogore/blob/main/notebooks/${id}.ipynb`;

/**
 * `/workshops.json`: every workshop for the editor extension and the notebooks, in the order of
 * the workshop list. They read the field names, so add fields and never rename one.
 */
export function workshopFeed() {
  const { workshops, lesson } = studyContent();
  const levels = ["warm-up", "interview", "deep"];
  return [...workshops]
    .sort((a, b) => levels.indexOf(a.level) - levels.indexOf(b.level) || a.minutes - b.minutes)
    .map(({ starter: _starter, solution: _solution, lessons, ...item }) => ({
      ...item,
      url: `${site}/workshops/${item.id}`,
      notebook: notebook(item.id),
      starter: `${site}/workshops/${item.id}.py`,
      solution: `${site}/workshops/solutions/${item.id}.py`,
      lessons: lessons.flatMap((id) => {
        const found = lesson.get(id);
        return found ? [{ title: found.title, url: `${site}/lessons/${id}` }] : [];
      }),
    }));
}
