import type { CorePack, LocalePack } from "@cogore/schema";

type Manifest = { core: { path: string }; locales: Record<string, { path: string }> };
let manifest: Promise<Manifest> | undefined;
let core: Promise<CorePack> | undefined;
const texts = new Map<string, Promise<LocalePack>>();

/** Only files under this site's /packs/ folder. */
async function packFile<T>(path: string): Promise<T> {
  const url = new URL(path, new URL("/packs/", location.origin));
  if (url.origin !== location.origin || !url.pathname.startsWith("/packs/"))
    throw new Error("content");
  const response = await fetch(url);
  if (!response.ok) throw new Error("content");
  return (await response.json()) as T;
}
function readManifest(): Promise<Manifest> {
  manifest ??= packFile<Manifest>("/packs/manifest.json");
  manifest.catch(() => {
    manifest = undefined;
  });
  return manifest;
}

/** Level titles and briefs in one language (English when the language has no pack). */
export function loadText(locale: string): Promise<LocalePack> {
  let pending = texts.get(locale);
  if (!pending) {
    pending = readManifest().then((value) =>
      packFile<LocalePack>((value.locales[locale] ?? value.locales.en)?.path ?? ""),
    );
    texts.set(locale, pending);
    pending.catch(() => texts.delete(locale));
  }
  return pending;
}

/**
 * The core content pack from this site (levels, parts and prices), read once per page.
 * Duel and room boards need the same pack that the server uses.
 */
export function loadCore(): Promise<CorePack> {
  core ??= readManifest().then((value) => packFile<CorePack>(value.core.path));
  core.catch(() => {
    core = undefined;
  });
  return core;
}

/** The part catalog as the board engine wants it. */
export function catalogOf(pack: CorePack) {
  return new Map(Object.values(pack.catalog.parts).map((part) => [part.id, part]));
}
