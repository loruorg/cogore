import type { BuiltChallenge, ChallengeText } from "@cogore/schema";
import {
  fitTitle,
  type Locale,
  languages,
  type PageImage,
  pageUrl,
  type StaticSeo,
} from "../components/seo/metadata";
import pages from "./challenge-pages.json";

/** The release builder supplies this scope only after it checks source and QA records. */
export type ChallengePageScope =
  | { mode: "development" }
  | {
      mode: "published";
      contentVersion: string;
      pages: Partial<Record<Locale, readonly string[]>>;
      lastModified: string;
    };
export interface ChallengePageData {
  contentVersion: string;
  challenges: readonly { challenge: BuiltChallenge; words: ChallengeText }[];
}
const route = (path: string, locale: Locale) => (locale === "en" ? path : `/${locale}${path}`);

export function challengePageScope(
  scope: ChallengePageScope,
  data: ChallengePageData,
  locale: Locale,
  pageId = "challenge-index",
) {
  if (scope.mode === "development") return { indexPolicy: "noindex" as const };
  if (
    scope.mode !== "published" ||
    scope.contentVersion !== data.contentVersion ||
    !scope.pages.en?.includes(pageId) ||
    !scope.pages[locale]?.includes(pageId) ||
    Object.entries(scope.pages).some(
      ([id, pages]) =>
        !Object.hasOwn(languages, id) ||
        !pages.includes("challenge-index") ||
        new Set(pages).size !== pages.length ||
        pages.some(
          (page) =>
            !scope.pages.en?.includes(page) ||
            (page !== "challenge-index" && !/^challenge:[a-z0-9][a-z0-9-]*$/.test(page)),
        ),
    ) ||
    !/^\d{4}-\d{2}-\d{2}$/.test(scope.lastModified) ||
    !Number.isFinite(Date.parse(scope.lastModified)) ||
    new Date(scope.lastModified).toISOString().slice(0, 10) !== scope.lastModified
  )
    throw new Error("Challenge page scope does not match the checked release input.");
  return { indexPolicy: "index" as const, lastModified: scope.lastModified };
}

/** A development build falls back to English for a challenge with no page text yet. */
function copy(locale: Locale, id?: string, development = false) {
  const entry = (name: Locale) => {
    const page = pages.locales[name];
    return id
      ? (page.challenges as Record<string, { title: string; description: string }>)[id]
      : page.catalog;
  };
  const words = entry(locale) ?? (development ? entry("en") : undefined);
  if (!words) throw new Error(`Challenge SEO text is missing: ${locale}/${id ?? "challenges"}`);
  if ([...words.description].length < 120 || [...words.description].length > 155)
    throw new Error(`Challenge SEO description length is invalid: ${locale}/${id ?? "challenges"}`);
  return words;
}

function base(
  data: ChallengePageData,
  locale: Locale,
  scope: ChallengePageScope,
  image: PageImage,
  id?: string,
): StaticSeo {
  const path = id ? `/c/${id}` : "/challenges";
  const pageId = id ? `challenge:${id}` : "challenge-index";
  const { indexPolicy } = challengePageScope(scope, data, locale, pageId);
  const words = copy(locale, id, scope.mode === "development");
  return {
    ...words,
    title: fitTitle(
      words.title,
      words.title.replace(/: system design challenge$/, ": system design"),
      words.title.replace(/: system design challenge$/, ""),
    ),
    locale,
    canonicalPath: route(path, locale),
    indexPolicy,
    image,
    ...(scope.mode === "published"
      ? {
          alternates: Object.fromEntries(
            Object.entries(scope.pages)
              .filter(([, pages]) => pages?.includes(pageId))
              .map(([locale]) => [locale, route(path, locale as Locale)]),
          ),
        }
      : {}),
  };
}

function breadcrumbs(locale: Locale, id?: string, title?: string) {
  return {
    "@context": "https://schema.org",
    "@type": "BreadcrumbList",
    itemListElement: [
      { "@type": "ListItem", position: 1, name: "Cogore", item: pageUrl("/") },
      {
        "@type": "ListItem",
        position: 2,
        name: copy(locale).title,
        item: pageUrl(route("/challenges", locale)),
      },
      ...(id
        ? [
            {
              "@type": "ListItem",
              position: 3,
              name: title,
              item: pageUrl(route(`/c/${id}`, locale)),
            },
          ]
        : []),
    ],
  };
}

export function challengeEntries(
  data: ChallengePageData,
  locale: Locale,
  scope: ChallengePageScope,
) {
  challengePageScope(scope, data, locale);
  if (scope.mode === "development") return [...data.challenges];
  const ids = scope.pages[locale] ?? [];
  for (const page of ids) {
    if (
      page !== "challenge-index" &&
      !data.challenges.some(({ challenge }) => page === `challenge:${challenge.spec.id}`)
    )
      throw new Error("Published challenge page has no matching content.");
  }
  return data.challenges.filter(({ challenge }) => ids.includes(`challenge:${challenge.spec.id}`));
}

export function challengeListSeo(
  data: ChallengePageData,
  locale: Locale,
  scope: ChallengePageScope,
  image: PageImage,
): StaticSeo {
  const head = base(data, locale, scope, image);
  const entries = challengeEntries(data, locale, scope);
  return {
    ...head,
    structuredData: [
      {
        "@context": "https://schema.org",
        "@type": "ItemList",
        name: head.title,
        description: head.description,
        url: pageUrl(head.canonicalPath),
        inLanguage: languages[locale].tag,
        numberOfItems: entries.length,
        itemListElement: entries.map(({ challenge, words }, index) => ({
          "@type": "ListItem",
          position: index + 1,
          name: words.title,
          url: pageUrl(route(`/c/${challenge.spec.id}`, locale)),
        })),
        ...(scope.mode === "published" ? { dateModified: scope.lastModified } : {}),
      },
      breadcrumbs(locale),
    ],
  };
}

export function challengeSeo(
  data: ChallengePageData,
  id: string,
  locale: Locale,
  scope: ChallengePageScope,
  image: PageImage,
): StaticSeo {
  const entry = data.challenges.find(({ challenge }) => challenge.spec.id === id);
  if (!entry) throw new Error(`Challenge is absent from the current content: ${id}`);
  const { challenge, words } = entry;
  const head = base(data, locale, scope, image, id);
  return {
    ...head,
    structuredData: [
      {
        "@context": "https://schema.org",
        "@type": "LearningResource",
        name: head.title,
        description: head.description,
        url: pageUrl(head.canonicalPath),
        inLanguage: languages[locale].tag,
        learningResourceType: "Challenge",
        educationalUse: "Practice",
        isAccessibleForFree: true,
        teaches: words.focus,
        version: data.contentVersion,
        hasPart: challenge.spec.stages.map(({ id }) => {
          const stage = words.stages[id];
          if (!stage) throw new Error(`Challenge stage text is missing: ${locale}/${id}`);
          return { "@type": "LearningResource", name: stage.title, description: stage.brief };
        }),
        ...(scope.mode === "published" ? { dateModified: scope.lastModified } : {}),
      },
      breadcrumbs(locale, id, words.title),
    ],
  };
}

export function challengeSeoRoutes(data: ChallengePageData, scope: ChallengePageScope) {
  if (scope.mode === "development") return [];
  return (Object.keys(scope.pages) as Locale[]).flatMap((locale) => {
    const entries = challengeEntries(data, locale, scope);
    return ["/challenges", ...entries.map(({ challenge }) => `/c/${challenge.spec.id}`)].map(
      (path) => ({
        path: route(path, locale),
        locale,
        type: "challenge" as const,
        indexPolicy: "index" as const,
        lastModified: scope.lastModified,
      }),
    );
  });
}
