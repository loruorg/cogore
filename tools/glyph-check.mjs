// Lists text characters that the bundled share-card fonts do not cover. No Rust build needed.
// It reads the same text as crates/render/build.rs: required-glyphs.txt, each locale catalog, and
// packages/content/text/<locale>. Add draft files with locale=path, for example zh=draft.json.
import { readdirSync, readFileSync, statSync } from "node:fs";
import path from "node:path";

const root = path.resolve(import.meta.dirname, "..");
const fonts = path.join(root, "crates/render/fonts");
const locales = ["en", "ru", "de", "es", "fr", "pt", "it", "tr", "zh", "ja", "ko"];
const drafts = process.argv.slice(2).map((arg) => {
  const [locale, file] = arg.split(/=(.*)/s);
  if (!locales.includes(locale) || !file) throw new Error(`Use locale=path, not ${arg}`);
  return { locale, file: path.resolve(file) };
});

// Code points with a real glyph, from cmap subtable format 4 or 12.
function codePoints(bytes) {
  const view = new DataView(bytes.buffer, bytes.byteOffset, bytes.byteLength);
  let cmap = -1;
  for (let i = 0; i < view.getUint16(4); i++) {
    const record = 12 + i * 16;
    if (bytes.toString("latin1", record, record + 4) === "cmap") cmap = view.getUint32(record + 8);
  }
  if (cmap < 0) throw new Error("Font has no cmap table");
  let best = -1;
  for (let i = 0; i < view.getUint16(cmap + 2); i++) {
    const record = cmap + 4 + i * 8;
    const id = `${view.getUint16(record)}.${view.getUint16(record + 2)}`;
    const format = view.getUint16(cmap + view.getUint32(record + 4));
    if (["3.10", "0.4", "3.1", "0.3"].includes(id) && [4, 12].includes(format))
      if (best < 0 || format === 12) best = cmap + view.getUint32(record + 4);
  }
  if (best < 0) throw new Error("Font has no Unicode cmap subtable");
  const result = new Set();
  if (view.getUint16(best) === 12) {
    for (let i = 0; i < view.getUint32(best + 12); i++) {
      const group = best + 16 + i * 12;
      const start = view.getUint32(group);
      for (let code = start; code <= view.getUint32(group + 4); code++)
        if (view.getUint32(group + 8) + code - start !== 0) result.add(code);
    }
    return result;
  }
  const segments = view.getUint16(best + 6) / 2;
  const ends = best + 14;
  const starts = ends + segments * 2 + 2;
  const deltas = starts + segments * 2;
  const ranges = deltas + segments * 2;
  for (let i = 0; i < segments; i++) {
    const end = view.getUint16(ends + i * 2);
    const delta = view.getUint16(deltas + i * 2);
    const range = view.getUint16(ranges + i * 2);
    for (let code = view.getUint16(starts + i * 2); code <= end && code !== 0xffff; code++) {
      let glyph = code;
      if (range) {
        const offset = ranges + i * 2 + range + (code - view.getUint16(starts + i * 2)) * 2;
        glyph = view.getUint16(offset);
        if (!glyph) continue;
      }
      if ((glyph + delta) & 0xffff) result.add(code);
    }
  }
  return result;
}

const covered = new Map();
const manifest = JSON.parse(readFileSync(path.join(fonts, "manifest.json"), "utf8"));
for (const entry of manifest.fonts) {
  const set = covered.get(entry.locale) ?? new Set();
  for (const code of codePoints(readFileSync(path.join(fonts, entry.file)))) set.add(code);
  covered.set(entry.locale, set);
}

const strings = (value) =>
  typeof value === "string"
    ? [value]
    : Array.isArray(value) || (value && typeof value === "object")
      ? Object.values(value).flatMap(strings)
      : [];
const jsonFiles = (target) =>
  statSync(target, { throwIfNoEntry: false })?.isDirectory()
    ? readdirSync(target)
        .sort()
        .flatMap((name) => jsonFiles(path.join(target, name)))
    : target.endsWith(".json")
      ? [target]
      : [];

const required = path.join(fonts, "required-glyphs.txt");
let files = 0;
let failed = 0;
for (const locale of locales) {
  const sources = [
    [required, readFileSync(required, "utf8")],
    ...[
      path.join(root, "packages/i18n/messages", `${locale}.json`),
      ...jsonFiles(path.join(root, "packages/content/text", locale)),
      ...drafts.filter((draft) => draft.locale === locale).map((draft) => draft.file),
    ].map((file) => [file, strings(JSON.parse(readFileSync(file, "utf8"))).join("")]),
  ];
  files += sources.length;
  const missing = new Map();
  for (const [file, text] of sources)
    for (const char of text) {
      const code = char.codePointAt(0);
      if (/\p{White_Space}/u.test(char) || missing.has(code)) continue;
      if (covered.get("all")?.has(code) || covered.get(locale)?.has(code)) continue;
      missing.set(code, `${char} ${path.relative(root, file)}`);
    }
  if (!missing.size) continue;
  failed += missing.size;
  console.error(`${locale}: ${missing.size} missing glyphs`);
  for (const [code, where] of [...missing].sort((a, b) => a[0] - b[0]))
    console.error(`  U+${code.toString(16).toUpperCase().padStart(4, "0")} ${where}`);
}
if (failed) {
  console.error("Use other words, or rebuild the subsets: crates/render/fonts/README.md.");
  process.exitCode = 1;
} else console.log(`Glyph check passed for ${locales.length} locales (${files} text files).`);
