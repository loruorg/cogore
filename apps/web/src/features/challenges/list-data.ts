import type { CatalogDefaults } from "@cogore/board/canonical";
import type { StageInput } from "@cogore/figures/models/stages";
import type { MessageKey } from "@cogore/i18n";
import type { BuiltChallenge, PartSpec, PriceTable, World } from "@cogore/schema";

/** The message keys of the challenge list. The page sends only these to the island. */
export const CHALLENGE_LIST_MESSAGES = [
  "nav.challenges",
  "challenge.all",
  "challenge.focus",
  "challenge.difficulty",
  "challenges.count",
  "challenge.unavailable",
  "challenge.invalidProgress",
  "challenge.syncHistory",
  "challenge.changed",
  "challenge.stages",
  "challenge.newVersion",
  "challenge.burnIn",
  "challenge.passed",
  "challenge.failed",
  "profile.stars",
  "challenge.complete",
  "challenges.lead",
  "challenges.statStarted",
  "challenges.statComplete",
  "map.difficulty",
] as const satisfies readonly MessageKey[];
export type ChallengeListMessageKey = (typeof CHALLENGE_LIST_MESSAGES)[number];

/** The island props of one row: only the filter fields. */
export interface ChallengeListRow {
  id: string;
  /** The worlds of its stages, without repeats. */
  worlds: World[];
  /** The highest stage difficulty. */
  difficulty: number;
}

/** The words of one row. The server HTML has them, so the island props do not. */
export interface ChallengeListText {
  title: string;
  focus: string;
  brief: string;
  /** Stage titles in stage order. Null: the stage has no title. */
  stages: (string | null)[];
}

/** The server render input of one row: its words and the boards of its thumbnail. */
export interface ChallengeListContent {
  text: ChallengeListText;
  levels: readonly StageInput[];
}

/**
 * The full data of one challenge: its stages, the price tables that its stages name, and
 * its parts. The list loads it only to recheck a saved attempt of that challenge.
 */
export interface ChallengeData {
  challenge: BuiltChallenge;
  prices: Record<string, PriceTable>;
  defaults: CatalogDefaults;
  catalog: PartSpec[];
}

/**
 * The URL of the data file of one challenge. The hash covers all data files of the build,
 * so a page asks only for the files that were built with it.
 */
export function challengeDataPath(contentVersion: string, hash: string, id: string): string {
  return `/packs/${contentVersion}/challenge-${id}.${hash}.json`;
}

/** Fetches one data file. A failed request or a wrong file makes the row unavailable. */
export async function fetchChallengeData(url: string, id: string): Promise<ChallengeData> {
  let data: Partial<ChallengeData> | null;
  try {
    const response = await fetch(url);
    if (!response.ok) throw new Error(`HTTP ${response.status}`);
    data = await response.json();
  } catch (cause) {
    throw new Error("challenge.unavailable", { cause });
  }
  if (
    data?.challenge?.spec?.id !== id ||
    typeof data.prices !== "object" ||
    data.prices === null ||
    typeof data.defaults !== "object" ||
    data.defaults === null ||
    !Array.isArray(data.catalog)
  )
    throw new Error("challenge.unavailable");
  return data as ChallengeData;
}

class DataNeeded extends Error {}

/**
 * Runs `read` first with stand-ins for the challenge data, so a challenge with no saved
 * attempt loads nothing. Each use of a stand-in (a property read, a key list, a type check)
 * throws. When `read` used a stand-in, or found progress, its result is discarded and `read`
 * runs again with the loaded data. So a shown result always comes from the full recheck.
 */
export async function withChallengeData<T>(
  load: () => Promise<ChallengeData>,
  read: (data: ChallengeData) => Promise<T>,
  hasProgress: (result: T) => boolean,
): Promise<T> {
  let used = false;
  const trap = () => {
    used = true;
    throw new DataNeeded("The challenge data is not loaded.");
  };
  // Every proxy trap of a stand-in is this function.
  const handler = new Proxy({}, { get: () => trap }) as ProxyHandler<object>;
  const standIn = <V extends object>(target: V) => new Proxy(target, handler) as V;
  const standIns = {
    challenge: standIn({}),
    prices: standIn({}),
    defaults: standIn({}),
    catalog: standIn([]),
  } as unknown as ChallengeData;
  try {
    const result = await read(standIns);
    if (!used && !hasProgress(result)) return result;
  } catch (error) {
    if (!used) throw error;
  }
  return read(await load());
}
