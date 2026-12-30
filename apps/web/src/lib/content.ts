import { createHash } from "node:crypto";
import { readFileSync, realpathSync, statSync } from "node:fs";
import { resolve, sep } from "node:path";
import { catalogForLevel, validatePackCatalogs, validatePackVersions } from "@cogore/content";
import type { Locale } from "@cogore/i18n";
import {
  type CorePack,
  CorePackSchema,
  type LocalePack,
  LocalePackSchema,
  type PackAsset,
  type PackManifest,
  PackManifestSchema,
} from "@cogore/schema";
import * as v from "valibot";
import { pathLevelTitle } from "./path-content";

export function assetBytes(root: string, asset: PackAsset): Buffer {
  if (
    !asset.path.split("/").every((part) => /^[A-Za-z0-9][A-Za-z0-9._-]*$/u.test(part)) ||
    !/^[a-f0-9]{64}$/u.test(asset.sha256) ||
    !Number.isSafeInteger(asset.bytes) ||
    asset.bytes < 1
  )
    throw new Error("Content asset descriptor is invalid.");
  const file = realpathSync(resolve(root, asset.path));
  if (
    !file.startsWith(root + sep) ||
    !statSync(file).isFile() ||
    statSync(file).size !== asset.bytes
  )
    throw new Error("Content asset path or size does not match.");
  const bytes = readFileSync(file);
  if (
    bytes.byteLength !== asset.bytes ||
    createHash("sha256").update(bytes).digest("hex") !== asset.sha256
  )
    throw new Error("Content asset hash does not match.");
  return bytes;
}

/** Build inputs keep their real pack and catalog identities before props drop metadata. */
function queueIdentities(core: CorePack): void {
  validatePackCatalogs(core);
  const levels = [
    ...Object.values(core.levels).map(({ spec }) => spec),
    ...Object.values(core.dailyReserve).map(({ spec }) => spec),
    ...Object.values(core.challenges).flatMap((challenge) => [
      ...challenge.spec.stages.map(({ level }) => level),
      ...Object.values(challenge.stages).map(({ spec }) => spec),
    ]),
  ];
  let hasV2 = false;
  for (const level of levels) {
    // A Path stage takes its catalog and prices from its own checked Path pack.
    if (level.lab?.kind === "path") continue;
    const catalog = catalogForLevel(core, level);
    const isQueue = level.lab?.kind === "workQueue";
    hasV2 ||= level.lab?.kind === "workQueue" && level.lab.source.schema === 2;
    if (!isQueue && !core.workQueueV2Catalog) continue;
    const prices = core.prices[level.priceTable];
    if (
      level.given.catalogVersion !== catalog.version ||
      (isQueue && level.simVersion !== core.simVersion) ||
      !prices ||
      prices.version !== level.priceTable ||
      level.given.priceTable !== prices.version
    )
      throw new Error(`Queue resources do not match the pack: ${level.id}`);
  }
  if (core.workQueueV2Catalog && !hasV2)
    throw new Error("The V2 catalog has no matching trusted level.");
}

/** A page that changes the shared content of a build would change every later page. */
function frozen<T>(value: T): T {
  if (typeof value === "object" && value !== null && !Object.isFrozen(value)) {
    Object.freeze(value);
    for (const child of Object.values(value)) frozen(child);
  }
  return value;
}
type Content = ReturnType<typeof checkedContent>;
const built = new Map<string, Content>();

/** The checked content packs. The files do not change during a build, so it reads them once. */
export function readContent(
  locale: Locale = "en",
  directory = process.env.COGORE_CONTENT_PACKS_DIR ?? "public/packs",
): Content {
  if (!import.meta.env.PROD) return checkedContent(locale, directory);
  const key = JSON.stringify([locale, resolve(directory)]);
  let content = built.get(key);
  if (!content) {
    content = frozen(checkedContent(locale, directory));
    built.set(key, content);
  }
  return content;
}

function checkedContent(locale: Locale, directory: string) {
  const root = realpathSync(resolve(directory));
  const manifest = v.parse(
    PackManifestSchema,
    JSON.parse(readFileSync(resolve(root, "manifest.json"), "utf8")),
  ) as PackManifest;
  const core = v.parse(
    CorePackSchema,
    JSON.parse(assetBytes(root, manifest.core).toString("utf8")),
  ) as CorePack;
  const locales = new Map<Locale, LocalePack>();
  for (const name of new Set<Locale>(["en", locale])) {
    const asset = manifest.locales[name];
    if (!asset) throw new Error(`Content locale is missing: ${name}`);
    const pack = v.parse(
      LocalePackSchema,
      JSON.parse(assetBytes(root, asset).toString("utf8")),
    ) as LocalePack;
    validatePackVersions(manifest, core, pack);
    if (pack.locale !== name) throw new Error("Content locale identity does not match.");
    locales.set(name, pack);
  }
  queueIdentities(core);
  const text = locales.get("en");
  const local = locales.get(locale);
  if (!text || !local) throw new Error("Content locale is missing.");
  return { manifest, core, text, local };
}

/** A separate build input supplies navigation only; it never enters current resources. */
export function readPrerequisites(
  ids: readonly string[],
  current: Pick<ReturnType<typeof readContent>, "core" | "text">,
  directory = process.env.COGORE_PREREQUISITE_PACKS_DIR,
) {
  let fallback: ReturnType<typeof readContent> | undefined;
  return ids.map((id) => {
    let selected = current;
    if (!selected.core.levels[id] || !selected.text.levels[id]) {
      if (directory) fallback ??= readContent("en", directory);
      if (fallback) selected = fallback;
    }
    const level = selected.core.levels[id];
    const words = selected.text.levels[id];
    if (!level || level.spec.id !== id || !words) {
      // A Path level (metal-08 for trading-link) is in its own checked Path pack.
      const title = pathLevelTitle(current.core, id);
      if (title) return { id, title, href: `/play/${id}` };
      throw new Error(`Challenge prerequisite is missing: ${id}`);
    }
    // Campaign routes currently ship in English. Their resources stay separate.
    return { id, title: words.title, href: `/play/${id}` };
  });
}
