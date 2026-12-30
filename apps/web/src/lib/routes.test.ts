import { describe, expect, it, vi } from "vitest";
import { readGuides } from "../features/guides/sources";
import { tools } from "../features/tools/tools";
import { keyFacts } from "./facts";
import {
  llmsDocument,
  type PublishedRoute,
  robotsDocument,
  sitemapDocument,
  sitemapGroups,
  sitemapIndex,
} from "./routes";

vi.mock("./challenge-seo-build", () => ({ publishedChallengeRoutes: () => [] }));
vi.mock("./map-content", () => ({
  readLevelMap: () => [{ id: "signal-01" }, { id: "signal-02" }],
}));
vi.mock("../features/code/problems", () => ({ readProblems: () => [{ id: "parking-lot" }] }));
vi.mock("../features/labs/registry", () => ({ labs: [{ id: "loss-spike" }] }));
vi.mock("../features/study/content", () => ({
  studyContent: () => ({
    tracks: [{ id: "pretraining", title: "Pretraining" }],
    lessons: [{ id: "adamw", track: "pretraining", title: "AdamW", summary: "One step." }],
    courses: [{ id: "data", title: "Training data", summary: "Choose a corpus." }],
    paths: [{ id: "pretraining", title: "Pretraining engineer", summary: "Plan a run." }],
    cases: [{ id: "ten-estimates" }],
    workshops: [{ id: "beam-search" }],
  }),
}));
// With no post, the blog index is noindex and the blog has no sitemap group.
vi.mock("../features/blog/sources", () => ({ readPosts: () => [] }));

const counts = {
  levels: 2,
  worlds: 1,
  lessons: 1,
  courses: 1,
  paths: 1,
  labs: 1,
  cases: 1,
  drills: 1,
  languages: 11,
};

describe("published crawl routes", () => {
  const indexed: PublishedRoute = {
    path: "/map",
    locale: "en",
    type: "site",
    indexPolicy: "index",
  };
  it("publishes only current indexed pages in one locale and type group", () => {
    const groups = sitemapGroups();
    // Guides come from the Markdown files; their own test checks the list.
    const guides = groups.find((group) => group.key === "en-guide");
    expect(guides?.routes.map((route) => route.path)).toEqual(
      expect.arrayContaining(["/guides", ...readGuides().map((guide) => `/guides/${guide.slug}`)]),
    );
    expect(
      groups
        .filter((group) => group !== guides)
        .map((group) => ({
          path: group.path,
          routes: group.routes.map((route) => route.path),
        })),
    ).toEqual([
      // Code practice problems; their practice pages are noindex.
      { path: "/sitemap-en-code.xml", routes: ["/code/parking-lot"] },
      // Level pages are /l/{id}; the play screens are noindex and stay out of sitemaps.
      { path: "/sitemap-en-level.xml", routes: ["/l/signal-01", "/l/signal-02"] },
      { path: "/sitemap-en-numbers.xml", routes: ["/numbers"] },
      {
        path: "/sitemap-en-site.xml",
        routes: [
          "/",
          "/about",
          "/code",
          "/courses",
          "/estimate",
          "/glossary",
          "/labs",
          "/lessons",
          "/map",
          "/open-source",
          "/paths",
          "/press",
          "/pricing",
          "/privacy",
          "/run",
          "/terms",
          "/tools",
          ...tools.map(({ id }) => `/tools/${id}`).sort(),
          "/train",
          "/vs",
        ],
      },
      // The skip tests (/paths/{id}/test) and /review are noindex and stay out.
      {
        path: "/sitemap-en-study.xml",
        routes: [
          "/courses/data",
          "/drills",
          "/interview",
          "/interview/ten-estimates",
          "/labs/loss-spike",
          "/lessons/adamw",
          "/paths/pretraining",
          "/workshops",
          "/workshops/beam-search",
        ],
      },
    ]);
    expect(sitemapIndex()).toContain("https://cogore.com/sitemap-en-site.xml");
    expect(robotsDocument).toContain("Allow: /\n");
    expect(robotsDocument).not.toContain("Disallow");
    expect(robotsDocument).toMatch(/User-agent: ClaudeBot\n(?:User-agent: .+\n)*Allow: \/\n/u);
    expect(robotsDocument).toContain("Sitemap: https://cogore.com/sitemap.xml");
  });
  it("excludes private pages and keeps actual locale and type groups separate", () => {
    const groups = sitemapGroups([
      indexed,
      { ...indexed, path: "/settings", indexPolicy: "noindex" },
      { ...indexed, path: "/fr/l/first-level", locale: "fr", type: "level" },
    ]);
    expect(groups.map((group) => group.key)).toEqual(["en-site", "fr-level"]);
    expect(sitemapDocument(groups.flatMap((group) => group.routes))).not.toContain("settings");
  });
  it("rejects duplicate routes and noncanonical paths", () => {
    expect(() => sitemapGroups([indexed, indexed])).toThrow(/Duplicate/);
    for (const path of ["/map/", "/map?q=1", "https://other.test/map", "/map#heading"])
      expect(() => sitemapGroups([{ ...indexed, path }])).toThrow(/page path/);
  });
  it("emits only an explicit valid content-version date", () => {
    expect(sitemapDocument([indexed])).not.toContain("lastmod");
    expect(sitemapDocument([{ ...indexed, lastModified: "2026-10-04" }])).toContain(
      "<lastmod>2026-10-04</lastmod>",
    );
    for (const lastModified of ["2026-02-30", "today", "2026-99-99"])
      expect(() => sitemapDocument([{ ...indexed, lastModified }])).toThrow();
  });
  it("keeps unknown source links out and rejects credentials or injected query data", () => {
    expect(llmsDocument(counts)).not.toContain("Repository");
    expect(llmsDocument(counts)).toContain("License: MIT.");
    expect(llmsDocument(counts)).toContain("[Training data](https://cogore.com/courses/data.md)");
    // The lessons are in /lessons.md. An assistant reads this file in one go.
    expect(llmsDocument(counts)).not.toContain("AdamW");
    expect(llmsDocument(counts)).toContain("(https://cogore.com/lessons.md)");
    expect(llmsDocument(counts).length).toBeLessThan(16_000);
    for (const { question } of keyFacts(counts))
      expect(llmsDocument(counts)).toContain(`- ${question} `);
    for (const guide of readGuides())
      expect(llmsDocument(counts)).toContain(`(https://cogore.com/guides/${guide.slug}.md)`);
    expect(llmsDocument(counts, "https://example.test/project")).toContain(
      "Source: [Repository](https://example.test/project)",
    );
    for (const url of [
      "http://example.test/project",
      "https://user:secret@example.test/project",
      "https://example.test/project?token=value",
      "https://example.test/project#heading",
    ])
      expect(() => llmsDocument(counts, url)).toThrow();
  });
});
