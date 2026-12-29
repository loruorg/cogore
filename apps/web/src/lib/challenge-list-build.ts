// This module runs on the local build host. It never enters a client island.
import { createHash } from "node:crypto";
import { readFileSync } from "node:fs";
import { resolve } from "node:path";
import { type CatalogDefaults, propertyDefaults } from "@cogore/board";
import type { Locale } from "@cogore/i18n";
import {
  CHALLENGE_LIST_MESSAGES,
  type ChallengeData,
  type ChallengeListContent,
  type ChallengeListRow,
} from "../features/challenges/list-data";
import { challengeCatalog } from "./challenge-catalog";
import { publishedChallengeList } from "./challenge-seo-build";

/**
 * The challenge list page of one locale. The island gets only the filter fields of each row
 * (about 3 KB). The server render gets the words and thumbnail boards through `content`.
 * The full data of a challenge is in its own file (`challengeDataFiles`).
 */
export function challengeListPage(locale: Locale) {
  const data = publishedChallengeList(locale);
  const content = new Map<string, ChallengeListContent>(
    data.challenges.map(({ challenge, words }) => [
      challenge.spec.id,
      {
        text: {
          title: words.title,
          focus: words.focus,
          brief: words.brief,
          stages: challenge.spec.stages.map(({ id }) => words.stages[id]?.title ?? null),
        },
        levels: challenge.spec.stages.map(({ level }) => level),
      },
    ]),
  );
  const challenges: ChallengeListRow[] = data.challenges.map(({ challenge }) => {
    const levels = challenge.spec.stages.map(({ level }) => level);
    return {
      id: challenge.spec.id,
      worlds: [...new Set(levels.map(({ world }) => world))],
      difficulty: Math.max(0, ...levels.map(({ difficulty }) => difficulty)),
    };
  });
  return {
    /** The SEO input of the page (challengeListSeo). */
    page: { contentVersion: data.contentVersion, challenges: data.challenges },
    props: {
      challenges,
      content: (id: string) => {
        const entry = content.get(id);
        if (!entry) throw new Error(`The challenge list row is missing: ${id}`);
        return entry;
      },
      messages: Object.fromEntries(
        CHALLENGE_LIST_MESSAGES.map((key) => [key, data.messages[key]]),
      ) as Record<(typeof CHALLENGE_LIST_MESSAGES)[number], string>,
      locale,
      contentVersion: data.contentVersion,
      simVersion: data.simVersion,
      dataHash: challengeDataFiles().hash,
      worldLabel: data.worldLabel,
      worldNames: data.worldNames,
    },
  };
}

/**
 * The data of one challenge for the recheck of a saved attempt on the list page: the same
 * parts and defaults as on the challenge page, and the price tables that its stages name.
 */
export function challengeData(
  data: Pick<ReturnType<typeof publishedChallengeList>, "core" | "prices">,
  challenge: ChallengeData["challenge"],
): ChallengeData {
  const catalog = challengeCatalog(data.core, [challenge]);
  const tables = new Set([
    ...challenge.spec.stages.map(({ level }) => level.priceTable),
    ...Object.values(challenge.stages).map(({ spec }) => spec.priceTable),
  ]);
  return {
    challenge,
    // A Path stage has its price table in its Path pack, not here (as on the list before).
    prices: Object.fromEntries(
      [...tables].sort().flatMap((table) => {
        const price = data.prices[table];
        return price ? [[table, price]] : [];
      }),
    ),
    defaults: Object.fromEntries(
      catalog.map((part) => [part.id, propertyDefaults(part)]),
    ) as CatalogDefaults,
    catalog,
  };
}

let files: { key: string; value: ReturnType<typeof buildFiles> } | undefined;
function buildFiles() {
  // English lists every published challenge; another locale lists a subset.
  const data = publishedChallengeList("en");
  const list = data.challenges.map(({ challenge }) => ({
    id: challenge.spec.id,
    json: JSON.stringify(challengeData(data, challenge)),
  }));
  const digest = createHash("sha256");
  for (const { id, json } of list) digest.update(`${id}\n${json}\n`);
  return {
    contentVersion: data.contentVersion,
    hash: digest.digest("hex").slice(0, 16),
    files: list,
  };
}

/**
 * The data files of the published challenges (see `challengeDataPath`). Their names have one
 * hash of all their bytes, so a new build never reuses the name of an old file.
 */
export function challengeDataFiles() {
  // The pack manifest names the hash of each pack file, so its bytes are the cache key.
  const directory = resolve(process.env.COGORE_CONTENT_PACKS_DIR ?? "public/packs");
  const key = createHash("sha256")
    .update(directory)
    .update(readFileSync(resolve(directory, "manifest.json")))
    .digest("hex");
  if (files?.key !== key) files = { key, value: buildFiles() };
  return files.value;
}
