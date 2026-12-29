import type { PageImage } from "../components/seo/metadata";
import labPreviews from "../features/labs/previews.json";
import pagePreviews from "../features/previews/previews.json";

type Previews = Readonly<Record<string, { sha256: string; alt: string } | undefined>>;
const labs: Previews = labPreviews;
const pages: Previews = pagePreviews;

/** The link preview of a page (`home`, `paths`, `path-pretraining`). Others share the home one. */
export function pageImage(
  id: keyof typeof pagePreviews | `course-${string}` | `path-${string}`,
): PageImage {
  const { sha256, alt } = pages[id] ?? pagePreviews.home;
  return { path: `/og/pages/${sha256}.png`, alt, width: 1200, height: 630 };
}
export function labImage(id: string): PageImage {
  const preview = Object.hasOwn(labs, id) ? labs[id] : undefined;
  if (!preview) throw new Error(`Missing lab picture for ${id}. Run node tools/lab-images.mjs.`);
  return { path: `/og/labs/${preview.sha256}.png`, alt: preview.alt, width: 1200, height: 630 };
}
