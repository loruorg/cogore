import { createHash } from "node:crypto";
import { readFileSync } from "node:fs";
import { resolve } from "node:path";
import type { Locale, PageImage } from "../components/seo/metadata";

const hash = (bytes: Buffer) => createHash("sha256").update(bytes).digest("hex");

export function challengePageImage(locale: Locale, id?: string): PageImage {
  const publicRoot = resolve(process.env.COGORE_WEB_PUBLIC_DIR ?? "public");
  const contentRoot = resolve(process.env.COGORE_CONTENT_PACKS_DIR ?? resolve(publicRoot, "packs"));
  const record = JSON.parse(readFileSync(resolve(publicRoot, "og/pages.json"), "utf8"));
  const manifest = JSON.parse(readFileSync(resolve(contentRoot, "manifest.json"), "utf8"));
  const source = readFileSync(resolve("src/lib/challenge-pages.json"));
  const ui = readFileSync(resolve(`../../packages/i18n/messages/${locale}.json`));
  if (
    record.version !== 1 ||
    record.contentVersion !== manifest.contentVersion ||
    record.challengeSources?.metadataSha256 !== hash(source) ||
    record.challengeSources?.coreSha256 !== manifest.core.sha256 ||
    record.challengeSources?.localeSha256?.[locale] !== manifest.locales[locale]?.sha256 ||
    record.challengeSources?.uiSha256?.[locale] !== hash(ui)
  )
    throw new Error("The challenge images do not match the current source and content.");
  const key = id ? `challenge-${locale}-${id}` : `challenges-${locale}`;
  const image = record.images[key];
  if (!image || !/^\/og\/board\/[a-f0-9]{64}\.png$/.test(image.path))
    throw new Error(`The challenge image is missing: ${key}`);
  const bytes = readFileSync(resolve(publicRoot, image.path.slice(1)));
  if (
    hash(bytes) !== image.sha256 ||
    bytes.length < 33 ||
    bytes.toString("hex", 0, 8) !== "89504e470d0a1a0a" ||
    bytes.toString("ascii", 12, 16) !== "IHDR" ||
    bytes.readUInt32BE(16) !== 1200 ||
    bytes.readUInt32BE(20) !== 630 ||
    image.width !== 1200 ||
    image.height !== 630 ||
    typeof image.alt !== "string" ||
    !image.alt.trim()
  )
    throw new Error(`The challenge image bytes do not match: ${key}`);
  return image as PageImage;
}
