import { createHash } from "node:crypto";
import { readFile } from "node:fs/promises";
import path from "node:path";
import { selectedChallengeImages } from "./challenge-image-scope.mjs";

export const sha256 = (bytes) => createHash("sha256").update(bytes).digest("hex");

/**
 * The names that the web board shows for Path lab parts and for the zones of Path boards
 * (partName in packages/board). A test keeps the two lists equal.
 */
export const PATH_PART_NAMES = Object.freeze({
  "geo.city": "City",
  "geo.ground": "Ground station",
  "geo.landing": "Cable landing",
  "geo.tower": "Radio tower",
  "geo.sat": "Satellite",
  "geo.sat.forward": "Relay satellite",
  "geo.earth.100g": "Fiber 100G",
  "geo.laser.200g": "Laser link 200G",
  "geo.radio.100g": "Radio link 100G",
  "hw.core": "CPU core",
  "hw.dram": "DRAM",
  "hw.gpu.h100": "GPU (H100)",
  "hw.l1": "L1 cache",
  "hw.l2": "L2 cache",
  "hw.l3": "L3 cache",
  "hw.nic": "NIC",
  "hw.numa": "NUMA link",
  "hw.nvme": "NVMe drive",
  "hw.pcie": "PCIe bus",
  "net.ib.ndr": "InfiniBand switch",
  "net.nvswitch": "NVLink switch",
  "net.switch.leaf": "Leaf switch",
  "net.switch.spine": "Spine switch",
  "net.switch.tor": "Top-of-rack switch",
  "zone.az": "Zone",
  "zone.datacenter": "Data center",
  "zone.host": "Host",
  "zone.region": "Region",
  "zone.vpc": "Network",
});

/** The web board name of a Path part or zone type. An unknown type reads as capitalized words. */
export function pathPartName(type) {
  return (
    PATH_PART_NAMES[type] ??
    type
      .split(/[.-]/)
      .map((word) => word.charAt(0).toUpperCase() + word.slice(1))
      .join(" ")
  );
}

/** The renderer receives only the given board. No reference or saved design is read.
 * Queue lab challenges name their roles. Path stages use the part and zone names of the
 * web board. Other challenges use the catalog part names. */
export function challengePartLabels(level, messages) {
  if (level.lab?.kind === "path")
    return Object.fromEntries(
      [
        ...new Set(
          [...(level.given.parts ?? []), ...(level.given.zones ?? [])].map((item) => item.type),
        ),
      ].map((type) => [type, pathPartName(type)]),
    );
  if (level.lab?.kind !== "workQueue") return undefined;
  const v2 = level.lab.source.schema === 2;
  const keys = v2
    ? Object.fromEntries(
        ["producer", "inbox", "worker", "dispatcher", "timer", "records"].map((role) => [
          `queue.${role}`,
          `challenge.workQueueV2.role.${role === "records" ? "store" : role}`,
        ]),
      )
    : {
        "client.web": "challenge.workQueue.producer",
        "queue.work": "challenge.workQueue.queue",
        "svc.worker": "challenge.workQueue.worker",
      };
  return Object.fromEntries(
    [...new Set(level.given.parts.map((part) => part.type))].map((type) => {
      const label = messages?.[keys[type]];
      if (typeof label !== "string" || !label.trim() || label.trim() !== label)
        throw new Error(`Challenge preview label is missing: ${type}`);
      return [type, label];
    }),
  );
}

/**
 * A Path stage uses the Path catalog of its own checked Path pack (the main pack has the
 * base catalog only): the base parts of that pack and its part extension, under the
 * version of its part map. Each asset must match its descriptor.
 */
export async function readPathStageCatalogs(contentRoot, ids) {
  const wanted = new Set(ids);
  const catalogs = {};
  if (!wanted.size) return catalogs;
  const asset = async (folder, row) => {
    if (!row.path.split("/").every((p) => /^[a-zA-Z0-9][a-zA-Z0-9._-]*$/.test(p)))
      throw new Error("A Path asset path is invalid.");
    const bytes = await readFile(path.join(folder, row.path));
    if (sha256(bytes) !== row.sha256 || bytes.length !== row.bytes)
      throw new Error(`A Path asset does not match its descriptor: ${row.path}`);
    return JSON.parse(bytes);
  };
  const index = JSON.parse(await readFile(path.join(contentRoot, "path-builds.json"), "utf8"));
  for (const row of index.packs ?? []) {
    const manifest = await asset(contentRoot, row);
    const folder = path.join(contentRoot, path.dirname(row.path));
    const core = await asset(folder, manifest.core);
    const found = Object.keys(core.levels ?? {}).filter((id) => wanted.has(id));
    if (!found.length) continue;
    const resources = await asset(folder, manifest.path);
    const extension = await asset(folder, resources.partsExtension);
    const map = await asset(folder, resources.partMap);
    const catalog = {
      version: map.partCatalog.version,
      parts: { ...core.catalog.parts, ...extension.parts },
    };
    for (const id of found) catalogs[id] = catalog;
  }
  return catalogs;
}

export function challengeImageInputs(core, texts, metadata, catalogs, scope, pathCatalogs = {}) {
  const cards = {},
    descriptions = {};
  const selected = selectedChallengeImages(core, Object.keys(texts), scope);
  for (const [locale, selection] of Object.entries(selected)) {
    // A development build shows English where a translation does not exist yet.
    // A published scope needs the exact locale text and metadata.
    const development = scope?.mode === "development";
    const fallback = (value, english) => value ?? (development ? english : undefined);
    const text = texts[locale];
    const copy = fallback(metadata.locales[locale], metadata.locales.en);
    if (!copy) throw new Error(`Challenge SEO text is missing: ${locale}`);
    const challenges = selection.ids.map((id) => core.challenges[id]);
    const wordsFor = (id) => fallback(text.challenges[id], texts.en?.challenges[id]);
    for (const challenge of challenges) {
      const id = challenge.spec.id;
      const words = wordsFor(id);
      const first = challenge.spec.stages[0]?.level;
      if (!words || !fallback(copy.challenges[id], metadata.locales.en?.challenges[id]) || !first)
        throw new Error(`Challenge page source is missing: ${locale}/${id}`);
      const catalog =
        first.lab?.kind === "path"
          ? pathCatalogs[first.id]
          : first.lab?.kind === "workQueue" && first.lab.source.schema === 2
            ? core.workQueueV2Catalog
            : core.catalog;
      if (!catalog || first.given.catalogVersion !== catalog.version)
        throw new Error(`Challenge preview catalog does not match: ${id}`);
      const key = `challenge-${locale}-${id}`;
      cards[key] = {
        kind: "board",
        board: first.given,
        catalog,
        title: words.title,
        resultLine: words.focus,
        theme: "oxblood",
        locale,
        partLabels: challengePartLabels(first, catalogs?.[locale]),
      };
      descriptions[key] = `${words.title}: ${words.focus}`;
    }
    const first = challenges[0];
    if (first && selection.index) {
      const key = `challenges-${locale}`;
      cards[key] = {
        ...cards[`challenge-${locale}-${first.spec.id}`],
        title: copy.catalog.title,
      };
      descriptions[key] = `${copy.catalog.title}: ${wordsFor(first.spec.id).title}`;
    }
  }
  return { cards, descriptions };
}

export async function readChallengeImageInputs(root, contentRoot, core, manifest, scope) {
  const source = await readFile(path.join(root, "apps/web/src/lib/challenge-pages.json"));
  const metadata = JSON.parse(source);
  const texts = {},
    localeSha256 = {},
    uiSha256 = {},
    catalogs = {};
  const selected = selectedChallengeImages(core, Object.keys(manifest.locales), scope);
  if (
    scope.mode === "published" &&
    (scope.release?.metadataSha256 !== sha256(source) ||
      scope.release?.core?.sha256 !== manifest.core.sha256)
  )
    throw new Error("The image source does not match the verified release.");
  for (const locale of Object.keys(selected)) {
    const asset = manifest.locales[locale];
    if (
      !/^[a-z]{2}$/.test(locale) ||
      !asset.path.split("/").every((p) => /^[a-zA-Z0-9][a-zA-Z0-9._-]*$/.test(p))
    )
      throw new Error("Challenge locale asset path is invalid.");
    const bytes = await readFile(path.join(contentRoot, asset.path));
    if (sha256(bytes) !== asset.sha256 || bytes.length !== asset.bytes)
      throw new Error(`Challenge locale asset bytes do not match: ${locale}`);
    const text = JSON.parse(bytes);
    if (text.locale !== locale || text.contentVersion !== manifest.contentVersion)
      throw new Error(`Challenge locale identity does not match: ${locale}`);
    const ui = await readFile(path.join(root, `packages/i18n/messages/${locale}.json`));
    if (
      scope.mode === "published" &&
      (scope.release.locales[locale]?.asset?.sha256 !== asset.sha256 ||
        scope.release.locales[locale]?.uiSha256 !== sha256(ui))
    )
      throw new Error("The image locale does not match the verified release.");
    catalogs[locale] = JSON.parse(ui);
    uiSha256[locale] = sha256(ui);
    texts[locale] = text;
    localeSha256[locale] = asset.sha256;
  }
  const pathStages = Object.values(selected).flatMap(({ ids }) =>
    ids.flatMap((id) => {
      const first = core.challenges[id]?.spec.stages[0]?.level;
      return first?.lab?.kind === "path" ? [first.id] : [];
    }),
  );
  return {
    ...challengeImageInputs(
      core,
      texts,
      metadata,
      catalogs,
      scope,
      await readPathStageCatalogs(contentRoot, pathStages),
    ),
    metadataSha256: sha256(source),
    coreSha256: manifest.core.sha256,
    localeSha256,
    uiSha256,
  };
}
