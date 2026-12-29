// This module runs on the local build host. It never enters a client island.
import { createHash } from "node:crypto";
import { lstatSync, readFileSync } from "node:fs";
import { resolve } from "node:path";
import { type Locale, locales } from "@cogore/i18n";
import { type CorePack, type LocalePack, PackAssetSchema } from "@cogore/schema";
import * as v from "valibot";
import { verifyChallengeRelease } from "../../../../tools/challenge-release-verifier.mjs";
import { challengeArtwork } from "./challenge-artwork";
import { challengeCatalog } from "./challenge-catalog";
import {
  type ChallengePageData,
  type ChallengePageScope,
  challengeEntries,
  challengeSeoRoutes,
} from "./challenge-seo";
import { challengePaths, readChallenges } from "./challenges";
import { readContent } from "./content";
import { pathLevelTitle } from "./path-content";

const digest = v.pipe(v.string(), v.regex(/^[a-f0-9]{64}$/));
const releasedLocale = v.strictObject({
  asset: PackAssetSchema,
  uiSha256: digest,
  pageIds: v.array(v.string()),
  pageHashes: v.record(v.string(), digest),
  qaHashes: v.record(v.string(), digest),
  qaSourceSha256: v.optional(digest),
});
const releaseSchema = v.strictObject({
  schema: v.literal(1),
  contentVersion: v.string(),
  lastModified: v.string(),
  core: PackAssetSchema,
  metadataSha256: digest,
  locales: v.record(v.picklist(locales), releasedLocale),
});
const hash = (bytes: Buffer) => createHash("sha256").update(bytes).digest("hex");
function bytes(file: string) {
  const stat = lstatSync(file);
  if (!stat.isFile() || stat.size > 32 * 1024 * 1024)
    throw new Error("The page release source must be a bounded regular file.");
  return readFileSync(file);
}

export function loadChallengeScope({
  repository = resolve("../.."),
  pack = resolve(process.env.COGORE_CONTENT_PACKS_DIR ?? "public/packs"),
  mode = process.env.COGORE_CHALLENGE_MODE,
  input = process.env.COGORE_CHALLENGE_RELEASE_INPUT ?? resolve(pack, "challenge-release.json"),
  dated = process.env.COGORE_CHALLENGE_DATED_SOURCE ??
    resolve(repository, "packages/content/challenge-versions.json"),
  verify = verifyChallengeRelease,
}: {
  repository?: string;
  pack?: string;
  mode?: string;
  input?: string;
  dated?: string;
  verify?: typeof verifyChallengeRelease;
} = {}): ChallengePageScope {
  if (mode === "development") return { mode: "development" };
  if (mode && mode !== "production") throw new Error("Unknown challenge publication mode.");
  const inputBytes = bytes(input);
  const release = v.parse(releaseSchema, JSON.parse(inputBytes.toString("utf8")));
  // Rust owns QA, threshold, glossary and source-payload checks. A current local
  // build receipt also prevents an old CLI from using an old task or gate.
  verify({ root: repository, pack, input, dated });
  if (!bytes(input).equals(inputBytes))
    throw new Error("The release input changed during its check.");
  const { core, manifest, text } = readContent("en", pack);
  if (
    release.contentVersion !== manifest.contentVersion ||
    JSON.stringify(release.core) !== JSON.stringify(manifest.core) ||
    release.metadataSha256 !==
      hash(bytes(resolve(repository, "apps/web/src/lib/challenge-pages.json"))) ||
    !release.locales.en
  )
    throw new Error("The checked page release does not match its current source.");
  const pages: Partial<Record<Locale, readonly string[]>> = {};
  for (const locale of locales) {
    const entry = release.locales[locale];
    if (!entry) continue;
    readContent(locale, pack);
    const ids = entry.pageIds;
    if (
      JSON.stringify(entry.asset) !== JSON.stringify(manifest.locales[locale]) ||
      entry.uiSha256 !==
        hash(bytes(resolve(repository, `packages/i18n/messages/${locale}.json`))) ||
      !ids.includes("challenge-index") ||
      ids.length < 2 ||
      new Set(ids).size !== ids.length ||
      ids.some(
        (id) =>
          id !== "challenge-index" &&
          (!id.startsWith("challenge:") || !core.challenges[id.slice(10)]),
      ) ||
      ids.some((id) => !release.locales.en?.pageIds.includes(id)) ||
      Object.keys(entry.pageHashes).sort().join() !== [...ids].sort().join() ||
      (locale === "en"
        ? Object.keys(entry.qaHashes).length !== 0 || entry.qaSourceSha256 !== undefined
        : Object.keys(entry.qaHashes).sort().join() !== [...ids].sort().join() ||
          entry.qaSourceSha256 !==
            hash(bytes(resolve(repository, `packages/content/text/${locale}/_qa.json`))))
    )
      throw new Error(`The checked page locale does not match its current source: ${locale}`);
    pages[locale] = ids;
  }
  const scope: ChallengePageScope = {
    mode: "published",
    contentVersion: release.contentVersion,
    lastModified: release.lastModified,
    pages,
  };
  // The shared route helper checks the date and each exact known page ID.
  challengeSeoRoutes(
    {
      contentVersion: core.contentVersion,
      challenges: Object.values(core.challenges).map((challenge) => {
        const words = text.challenges[challenge.spec.id];
        if (!words) throw new Error("The approved English challenge text is missing.");
        return { challenge, words };
      }),
    },
    scope,
  );
  return scope;
}
let scope: ChallengePageScope | undefined;
export function readChallengeScope() {
  scope ??= loadChallengeScope();
  return scope;
}
export function challengeLocaleAllowed(locale: Locale, pageId = "challenge-index") {
  const selected = readChallengeScope();
  return selected.mode === "development" || !!selected.pages[locale]?.includes(pageId);
}
export function publishedWorldLabels(
  data: ChallengePageData,
  messages: Readonly<Record<string, string>>,
) {
  const worldLabel = messages["challenge.world"];
  if (!worldLabel?.trim()) throw new Error("The published World label is missing.");
  const worlds = new Set(
    data.challenges.flatMap(({ challenge }) =>
      challenge.spec.stages.map(({ level }) => level.world),
    ),
  );
  const worldNames = Object.fromEntries(
    [...worlds].map((world) => {
      const name = messages[`world.${world}`];
      if (!name?.trim()) throw new Error(`The published world name is missing: ${world}`);
      return [world, name];
    }),
  );
  return { worldLabel, worldNames };
}
export function publishedChallengeList(locale: Locale = "en") {
  const data = readChallenges(locale);
  const selected = readChallengeScope();
  const published = { ...data, challenges: challengeEntries(data, locale, selected) };
  return selected.mode === "development"
    ? published
    : { ...published, ...publishedWorldLabels(published, data.messages) };
}
/**
 * The prerequisite links of a published challenge page. A Path level is in its own Path
 * pack: its title there in the page locale, else in English.
 */
export function publishedPrerequisites(
  ids: readonly string[],
  local: Pick<LocalePack, "levels">,
  core: CorePack,
  locale: Locale,
  directory?: string,
) {
  return ids.map((id) => {
    const title = local.levels[id]?.title ?? pathLevelTitle(core, id, locale, directory);
    if (!title?.trim())
      throw new Error(`A localized prerequisite title is missing: ${locale}/${id}`);
    return { id, title, href: `/play/${id}` };
  });
}
export function publishedChallengePaths(locale: Locale) {
  const selected = readChallengeScope();
  if (selected.mode === "development") return challengePaths(locale);
  const data = readChallenges(locale);
  const { local } = readContent(locale);
  return challengeEntries(data, locale, selected).map(({ challenge, words }) => {
    const catalog = challengeCatalog(data.core, [challenge]);
    const first = challenge.spec.stages[0];
    if (!first) throw new Error(`Challenge stages are missing: ${challenge.spec.id}`);
    return {
      params: { slug: challenge.spec.id, locale },
      props: {
        challenge,
        words,
        catalog,
        locale,
        prices: data.prices,
        defaults: data.defaults,
        contentVersion: data.contentVersion,
        simVersion: data.simVersion,
        messages: data.messages,
        artwork: challengeArtwork(first.level.given, catalog, data.messages, first.level),
        prerequisites: publishedPrerequisites(
          challenge.spec.prerequisites,
          local,
          data.core,
          locale,
        ),
        alternates: Object.fromEntries(
          Object.entries(selected.pages)
            .filter(([, ids]) => ids?.includes(`challenge:${challenge.spec.id}`))
            .map(([name]) => [name, `${name === "en" ? "" : `/${name}`}/c/${challenge.spec.id}`]),
        ),
      },
    };
  });
}

export function publishedChallengeRoutes() {
  const selected = readChallengeScope();
  return selected.mode === "development" ? [] : challengeSeoRoutes(readChallenges("en"), selected);
}
