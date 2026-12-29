import { readFileSync } from "node:fs";
import type { BuiltChallenge, ChallengeText } from "@cogore/schema";
import { describe, expect, it } from "vitest";
import { type Locale, languages, metadata, type PageImage } from "../components/seo/metadata";
import pages from "./challenge-pages.json";
import {
  type ChallengePageScope,
  challengeEntries,
  challengeListSeo,
  challengePageScope,
  challengeSeo,
  challengeSeoRoutes,
} from "./challenge-seo";

const read = (path: string) => JSON.parse(readFileSync(new URL(path, import.meta.url), "utf8"));
const challenge = {
  spec: read("../../../../packages/content/challenges/work-queue.json"),
} as BuiltChallenge;
const contentVersion = "local-metadata-test";
const locales = Object.keys(languages) as Locale[];
const image: PageImage = {
  path: "/og/board/local-test.png",
  width: 1200,
  height: 630,
  alt: "Local test preview",
};
const data = (locale: Locale) => ({
  contentVersion,
  challenges: [
    {
      challenge,
      words: read(
        `../../../../packages/content/text/${locale}/challenges/work-queue.json`,
      ) as ChallengeText,
    },
  ],
});
// Local test scope only. This is not QA evidence or publication approval.
const scope = {
  mode: "published",
  contentVersion,
  pages: Object.fromEntries(
    locales.map((locale) => [locale, ["challenge-index", "challenge:work-queue"]]),
  ),
  lastModified: "2026-10-04",
} as const;
describe("challenge metadata candidates", () => {
  it.each(locales)("builds full head records and exact stage entries for %s", (locale) => {
    const source = data(locale);
    const list = challengeListSeo(source, locale, scope, image);
    const detail = challengeSeo(source, "work-queue", locale, scope, image);
    for (const input of [list, detail]) {
      const output = metadata(input);
      if (output.request) throw new Error("Unexpected request mode");
      expect(output.robots).toBe("index, follow");
      expect(output.lang).toBe(languages[locale].tag);
      expect(output.alternates).toHaveLength(11);
      expect(output.alternates.some((entry) => entry.url === output.canonical)).toBe(true);
      expect(output.defaultUrl).toBe(
        locale === "en" ? output.canonical : output.canonical?.replace(`/${locale}/`, "/"),
      );
      expect(output.image?.width).toBe(1200);
      expect(output.image?.height).toBe(630);
      expect(output.structured).toHaveLength(2);
    }
    expect(list.description).not.toBe(detail.description);
    expect(list.title).not.toBe(detail.title);
    const resource = detail.structuredData?.[0];
    expect(resource?.["@type"]).toBe("LearningResource");
    expect(resource?.hasPart).toEqual(
      source.challenges[0]?.challenge.spec.stages.map(({ id }) => ({
        "@type": "LearningResource",
        name: source.challenges[0]?.words.stages[id]?.title,
        description: source.challenges[0]?.words.stages[id]?.brief,
      })),
    );
    expect(resource?.dateModified).toBe(scope.lastModified);
  });
  it("uses only selected published locales for alternates and sitemaps", () => {
    const subset: ChallengePageScope = {
      ...scope,
      pages: {
        en: ["challenge-index", "challenge:work-queue"],
        ja: ["challenge-index", "challenge:work-queue"],
      },
    };
    expect(challengeSeoRoutes(data("en"), subset).map((entry) => entry.path)).toEqual([
      "/challenges",
      "/c/work-queue",
      "/ja/challenges",
      "/ja/c/work-queue",
    ]);
    expect(
      Object.keys(challengeSeo(data("ja"), "work-queue", "ja", subset, image).alternates ?? {}),
    ).toEqual(["en", "ja"]);
    expect(() => challengeSeo(data("fr"), "work-queue", "fr", subset, image)).toThrow(/scope/);
  });
  it("keeps development routes noindex and outside alternates and sitemaps", () => {
    const development: ChallengePageScope = { mode: "development" };
    for (const locale of locales) {
      const source = data(locale);
      for (const input of [
        challengeListSeo(source, locale, development, image),
        challengeSeo(source, "work-queue", locale, development, image),
      ]) {
        expect(input.indexPolicy).toBe("noindex");
        expect(input.alternates).toBeUndefined();
        expect(input.structuredData?.[0]?.dateModified).toBeUndefined();
      }
      expect(challengeSeoRoutes(source, development)).toEqual([]);
    }
  });
  it("rejects stale versions, absent English, duplicate locales and false dates", () => {
    for (const input of [
      { ...scope, contentVersion: "old" },
      { ...scope, pages: { fr: ["challenge-index"] } },
      { ...scope, pages: { en: ["challenge-index", "challenge-index"] } },
      { ...scope, lastModified: "" },
      { ...scope, lastModified: "2026-02-30" },
      { ...scope, lastModified: "2026-99-99" },
    ])
      expect(() => challengePageScope(input as ChallengePageScope, data("en"), "en")).toThrow(
        /scope/,
      );
  });
  it("does not invent absent challenges or fill absent stage translations", () => {
    const source = data("en");
    expect(() => challengeSeo(source, "absent", "en", scope, image)).toThrow(/absent/);
    const changed = structuredClone(source);
    const first = changed.challenges[0];
    if (!first) throw new Error("Missing test challenge");
    delete first.words.stages.s1;
    expect(() => challengeSeo(changed, "work-queue", "en", scope, image)).toThrow(/stage text/);
  });
  it("has distinct, bounded authored descriptions in all candidate locales", () => {
    for (const page of Object.values(pages.locales)) {
      const descriptions = [
        page.catalog.description,
        ...Object.values(page.challenges).map((entry) => entry.description),
      ];
      expect(new Set(descriptions).size).toBe(descriptions.length);
      for (const description of descriptions) {
        expect([...description].length).toBeGreaterThanOrEqual(120);
        expect([...description].length).toBeLessThanOrEqual(155);
        expect(description).not.toContain("\u2014");
      }
    }
  });
  it("keeps partial locale approval out of routes, catalog rows and detail alternates", () => {
    const source = data("en");
    const second = structuredClone(source.challenges[0]);
    if (!second) throw new Error("Missing test challenge");
    second.challenge.spec.id = "second-queue";
    second.words.title = "Second queue";
    source.challenges.push(second);
    const partial: ChallengePageScope = {
      mode: "published",
      contentVersion,
      lastModified: "2026-10-04",
      pages: {
        en: ["challenge-index", "challenge:work-queue", "challenge:second-queue"],
        fr: ["challenge-index", "challenge:work-queue"],
      },
    };
    expect(challengeSeoRoutes(source, partial).map((entry) => entry.path)).toEqual([
      "/challenges",
      "/c/work-queue",
      "/c/second-queue",
      "/fr/challenges",
      "/fr/c/work-queue",
    ]);
    expect(
      challengeEntries(source, "fr", partial).map(({ challenge }) => challenge.spec.id),
    ).toEqual(["work-queue"]);
    expect(challengeListSeo(source, "fr", partial, image).structuredData?.[0]?.numberOfItems).toBe(
      1,
    );
    expect(() => challengeSeo(source, "second-queue", "fr", partial, image)).toThrow(/scope/);
    const copy = pages.locales.en.challenges as Record<
      string,
      { title: string; description: string }
    >;
    copy["second-queue"] = {
      ...pages.locales.en.challenges["work-queue"],
      title: "Second queue fixture",
    };
    try {
      expect(challengeSeo(source, "second-queue", "en", partial, image).alternates).toEqual({
        en: "/c/second-queue",
      });
    } finally {
      delete copy["second-queue"];
    }
  });
});
