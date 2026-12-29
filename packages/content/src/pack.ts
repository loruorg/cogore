import type {
  ChallengeText,
  CorePack,
  LevelText,
  LocalePack,
  PackAsset,
  PackManifest,
} from "@cogore/schema";

export type {
  BuiltChallenge,
  BuiltLevel,
  CorePack,
  Locale,
  LocalePack,
  PackAsset,
  PackManifest,
  ParValues,
} from "@cogore/schema";
export { catalogForLevel, validatePackCatalogs } from "./catalog";

export const PACK_SCHEMA = 1;

export function validatePackVersions(
  manifest: PackManifest,
  core: CorePack,
  locale: LocalePack,
): void {
  if ([manifest.schema, core.schema, locale.schema].some((schema) => schema !== PACK_SCHEMA))
    throw new Error("Unsupported content pack schema");
  if (
    manifest.contentVersion !== core.contentVersion ||
    core.contentVersion !== locale.contentVersion
  )
    throw new Error("Content pack versions do not match");
  if (manifest.simVersion !== core.simVersion) throw new Error("Simulation versions do not match");
}

/** Missing translated fields use the English field from the same content version. */
export function levelText(english: LocalePack, locale: LocalePack, id: string): LevelText {
  if (english.contentVersion !== locale.contentVersion)
    throw new Error("Locale versions do not match");
  const source = english.levels[id];
  if (!source) throw new Error(`Level text is missing: ${id}`);
  const translated = locale.levels[id];
  if (!translated) return source;
  return {
    ...source,
    ...translated,
    hints: [
      translated.hints?.[0] ?? source.hints[0],
      translated.hints?.[1] ?? source.hints[1],
      translated.hints?.[2] ?? source.hints[2],
    ],
    options: source.options ? { ...source.options, ...translated.options } : null,
    steps: source.steps ? { ...source.steps, ...translated.steps } : null,
    worked: { ...source.worked, ...translated.worked },
  };
}

export function challengeText(english: LocalePack, locale: LocalePack, id: string): ChallengeText {
  if (english.contentVersion !== locale.contentVersion)
    throw new Error("Locale versions do not match");
  const source = english.challenges[id];
  if (!source) throw new Error(`Challenge text is missing: ${id}`);
  const translated = locale.challenges[id];
  if (!translated) return source;
  const stages = Object.fromEntries(
    Object.entries(source.stages).map(([stage, words]) => {
      const local = translated.stages?.[stage];
      return [
        stage,
        !local
          ? words
          : {
              ...words,
              ...local,
              hints: [
                local.hints?.[0] ?? words.hints[0],
                local.hints?.[1] ?? words.hints[1],
                local.hints?.[2] ?? words.hints[2],
              ],
              options: words.options ? { ...words.options, ...local.options } : null,
              steps: words.steps ? { ...words.steps, ...local.steps } : null,
              worked: { ...words.worked, ...local.worked },
            },
      ];
    }),
  ) as Record<string, LevelText>;
  return { ...source, ...translated, stages };
}

export async function verifyPackBytes(asset: PackAsset, bytes: Uint8Array): Promise<void> {
  if (bytes.byteLength !== asset.bytes) throw new Error("Content pack size does not match");
  const digest = await crypto.subtle.digest("SHA-256", Uint8Array.from(bytes).buffer);
  const hash = Array.from(new Uint8Array(digest), (value) =>
    value.toString(16).padStart(2, "0"),
  ).join("");
  if (hash !== asset.sha256) throw new Error("Content pack hash does not match");
}
