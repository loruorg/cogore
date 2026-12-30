import { studyPlain } from "./markup";

export const site = "https://cogore.com";

/**
 * The page description of authored content: 120 to 155 characters (components/seo/metadata).
 * The summary comes first. The longest set of `facts` that fits follows it.
 */
export function describe(summary: string, facts: readonly string[]): string {
  const text = studyPlain(summary);
  const size = (value: string) => [...value].length;
  if (size(text) > 155) {
    const words = [...text].slice(0, 153).join("").split(" ").slice(0, -1).join(" ");
    return `${words.replace(/[,;:.]+$/u, "")}...`;
  }
  let best = text;
  for (let mask = 1; mask < 1 << facts.length; mask++) {
    const line = [text, ...facts.filter((_, index) => mask & (1 << index))].join(" ");
    if (size(line) <= 155 && size(line) > size(best)) best = line;
  }
  if (size(best) < 120) throw new Error(`The page description is too short: ${best}`);
  return best;
}

export const crumbs = (...items: readonly (readonly [name: string, path: string])[]) => ({
  "@context": "https://schema.org",
  "@type": "BreadcrumbList",
  itemListElement: [["Cogore", "/"] as const, ...items].map(([name, path], index) => ({
    "@type": "ListItem",
    position: index + 1,
    name,
    item: site + path,
  })),
});
export const provider = {
  "@type": "Organization",
  "@id": `${site}/#organization`,
  name: "Cogore",
  url: `${site}/`,
};
/** `PT1H20M`, the ISO 8601 form of a length. */
export const isoTime = (minutes: number) =>
  `PT${minutes >= 60 ? `${Math.floor(minutes / 60)}H` : ""}${minutes % 60 || minutes < 60 ? `${Math.round(minutes % 60)}M` : ""}`;
