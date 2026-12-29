import { resolve } from "node:path";
import { serializeProps } from "astro/runtime/server/serialize.js";
import { beforeAll, describe, expect, it, vi } from "vitest";
import { CHALLENGE_LIST_MESSAGES, challengeDataPath } from "../features/challenges/list-data";
import { GET, getStaticPaths } from "../optional-pages/challenge-data";
import { challengeCatalog } from "./challenge-catalog";
import { challengeDataFiles, challengeListPage } from "./challenge-list-build";
import { readChallenges } from "./challenges";

// The development packs of `pnpm content:dev`, as in the other build tests.
beforeAll(() => {
  vi.stubEnv("COGORE_CHALLENGE_MODE", "development");
  vi.stubEnv("COGORE_CONTENT_PACKS_DIR", resolve("apps/web/public/packs"));
});

// Each case parses the full development core pack (about 6 MB).
describe("challenge list page", { timeout: 60_000 }, () => {
  it("sends only the filter fields of each row to the island", () => {
    const { page, props } = challengeListPage("en");
    const source = readChallenges("en");
    expect(props.challenges.map(({ id }) => id)).toEqual(
      source.challenges.map(({ challenge }) => challenge.spec.id),
    );
    expect(page.challenges).toHaveLength(props.challenges.length);
    for (const [index, { challenge, words }] of source.challenges.entries()) {
      const levels = challenge.spec.stages.map(({ level }) => level);
      expect(props.challenges[index]).toEqual({
        id: challenge.spec.id,
        worlds: [...new Set(levels.map(({ world }) => world))],
        difficulty: Math.max(...levels.map(({ difficulty }) => difficulty)),
      });
      expect(props.content(challenge.spec.id)).toEqual({
        text: {
          title: words.title,
          focus: words.focus,
          brief: words.brief,
          stages: challenge.spec.stages.map(({ id }) => words.stages[id]?.title ?? null),
        },
        levels,
      });
    }
    expect(() => props.content("absent")).toThrow(/missing/);
    expect(Object.keys(props.messages)).toEqual([...CHALLENGE_LIST_MESSAGES]);
    expect(props.dataHash).toBe(challengeDataFiles().hash);
    // Astro sends no function: the island gets the rows, the words of the UI and versions.
    const serialized = serializeProps(props, {
      displayName: "ChallengeList",
      astroStaticSlot: true,
    });
    expect(serialized).toContain('"content":[0,null]');
    expect(serialized.length).toBeLessThan(8_000);
  });
});

describe("challenge data files", { timeout: 60_000 }, () => {
  it("hold for each challenge the data of its challenge page recheck", () => {
    const source = readChallenges("en");
    const { contentVersion, hash, files } = challengeDataFiles();
    expect(contentVersion).toBe(source.contentVersion);
    expect(hash).toMatch(/^[a-f0-9]{16}$/);
    expect(challengeDataFiles().hash).toBe(hash);
    expect(files.map(({ id }) => id)).toEqual(
      source.challenges.map(({ challenge }) => challenge.spec.id),
    );
    for (const { id, json } of files) {
      const data = JSON.parse(json);
      const challenge = source.core.challenges[id];
      expect(data.challenge).toEqual(challenge);
      if (!challenge) continue;
      const catalog = challengeCatalog(source.core, [challenge]);
      expect(data.catalog).toEqual(catalog);
      // The list had the union of all challenges; each lookup of this challenge stays equal.
      for (const part of data.catalog)
        expect(part).toEqual(source.catalog.find(({ id }) => id === part.id));
      expect(Object.keys(data.defaults).sort()).toEqual(catalog.map(({ id }) => id).sort());
      for (const [part, values] of Object.entries(data.defaults))
        expect(values).toEqual(source.defaults[part]);
      const tables = Object.values(challenge.stages).map(({ spec }) => spec.priceTable);
      for (const table of tables) expect(data.prices[table]).toEqual(source.prices[table]);
      for (const table of Object.keys(data.prices)) expect(tables).toContain(table);
    }
  });

  it("are the static routes of the build", async () => {
    const { contentVersion, hash, files } = challengeDataFiles();
    const paths = getStaticPaths();
    expect(paths.map(({ params }) => `/packs/${params.version}/${params.file}`)).toEqual(
      files.map(({ id }) => challengeDataPath(contentVersion, hash, id)),
    );
    const first = paths[0];
    if (!first) throw new Error("No challenge data file.");
    const response = await GET({ props: first.props } as unknown as Parameters<typeof GET>[0]);
    expect(response.headers.get("Content-Type")).toBe("application/json");
    expect(await response.text()).toBe(files[0]?.json);
  });
});
