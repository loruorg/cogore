import { readContent } from "../../lib/content";
import { plainText, postPath, sortPosts } from "../blog/blog";
import { readPosts } from "../blog/sources";
import { studyContent } from "../study/content";
import type { PageLink } from "./learn-data";

/** The most links of one kind on a page. Challenges get more: each one needs a page that names it. */
const MOST = 4;
const MOST_CHALLENGES = 10;

/** The site paths that a Markdown text links to: `/learn/caching`, `/vs/lru-vs-lfu`. */
export function linkedPaths(markdown: string): Set<string> {
  const found = new Set<string>();
  for (const [, path] of markdown.matchAll(/\]\((?:https:\/\/cogore\.com)?(\/[a-z0-9/-]+)[^)]*\)/g))
    if (path) found.add(path);
  return found;
}

const add = (map: Map<string, PageLink[]>, key: string, link: PageLink, most = MOST) => {
  const links = map.get(key) ?? [];
  if (links.length < most && !links.some((other) => other.id === link.id)) links.push(link);
  map.set(key, links);
};

let articles: Map<string, PageLink[]> | undefined;
/** Build only. The posts whose text links to this page, the newest first. */
export function articlesAbout(path: string): PageLink[] {
  if (!articles) {
    articles = new Map();
    for (const { slug, data, body } of sortPosts(readPosts()))
      for (const target of linkedPaths(body))
        add(articles, target, { id: slug, title: plainText(data.title), href: postPath(slug) });
  }
  return articles.get(path) ?? [];
}

let lessons: Map<string, PageLink[]> | undefined;
/** Build only. The lessons that name this concept. */
export function lessonsAbout(concept: string): PageLink[] {
  if (!lessons) {
    lessons = new Map();
    for (const { id, title, related } of studyContent().lessons)
      for (const name of related?.concepts ?? [])
        add(lessons, name, { id, title, href: `/lessons/${id}` });
  }
  return lessons.get(concept) ?? [];
}

let challenges: Map<string, PageLink[]> | undefined;
/** Build only. The challenges with a stage that tests this concept. */
export function challengesAbout(concept: string): PageLink[] {
  if (!challenges) {
    challenges = new Map();
    const { core, text } = readContent();
    for (const { spec } of Object.values(core.challenges)) {
      const title = text.challenges[spec.id]?.title;
      if (!title) continue;
      for (const { level } of spec.stages)
        for (const name of level.concepts)
          add(challenges, name, { id: spec.id, title, href: `/c/${spec.id}` }, MOST_CHALLENGES);
    }
  }
  return challenges.get(concept) ?? [];
}
