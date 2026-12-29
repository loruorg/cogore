import { createHash } from "node:crypto";
import { mkdirSync, mkdtempSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { afterEach, expect, it } from "vitest";
import { challengePageImage } from "./challenge-page-images";

const hash = (bytes: Buffer | string) => createHash("sha256").update(bytes).digest("hex");
const previous = process.cwd();
const previousPublic = process.env.COGORE_WEB_PUBLIC_DIR;
const previousPacks = process.env.COGORE_CONTENT_PACKS_DIR;
let root: string | undefined;
afterEach(() => {
  process.chdir(previous);
  for (const [key, value] of [
    ["COGORE_WEB_PUBLIC_DIR", previousPublic],
    ["COGORE_CONTENT_PACKS_DIR", previousPacks],
  ] as const) {
    if (value === undefined) delete process.env[key];
    else process.env[key] = value;
  }
  if (root) rmSync(root, { recursive: true, force: true });
  root = undefined;
});

it("binds the image to the exact current UI catalog and rejects old image records", () => {
  root = mkdtempSync(join(tmpdir(), "cogore-card-ui-"));
  const web = join(root, "apps/web");
  const publicRoot = join(web, "public");
  const uiPath = join(root, "packages/i18n/messages/fr.json");
  for (const directory of ["src/lib", "public/packs", "public/og/board"]) {
    mkdirSync(join(web, directory), { recursive: true });
  }
  mkdirSync(join(root, "packages/i18n/messages"), { recursive: true });
  writeFileSync(uiPath, '{"challenge.world":"Monde"}');
  writeFileSync(join(web, "src/lib/challenge-pages.json"), "{}");
  writeFileSync(
    join(publicRoot, "packs/manifest.json"),
    JSON.stringify({
      contentVersion: "fixture",
      core: { sha256: "core" },
      locales: { fr: { sha256: "fr" } },
    }),
  );
  // The reader checks image metadata. Native renderer tests check full PNG pixels.
  const png = Buffer.alloc(33);
  Buffer.from("89504e470d0a1a0a", "hex").copy(png);
  png.write("IHDR", 12);
  png.writeUInt32BE(1200, 16);
  png.writeUInt32BE(630, 20);
  const imagePath = `/og/board/${"a".repeat(64)}.png`;
  writeFileSync(join(publicRoot, imagePath), png);
  const record = {
    version: 1,
    contentVersion: "fixture",
    challengeSources: {
      metadataSha256: hash("{}"),
      coreSha256: "core",
      localeSha256: { fr: "fr" },
      uiSha256: { fr: hash('{"challenge.world":"Monde"}') },
    },
    images: {
      "challenge-fr-work-queue": {
        path: imagePath,
        sha256: hash(png),
        width: 1200,
        height: 630,
        alt: "File de travail",
      },
    },
  };
  const recordPath = join(publicRoot, "og/pages.json");
  writeFileSync(recordPath, JSON.stringify(record));
  process.chdir(web);
  process.env.COGORE_WEB_PUBLIC_DIR = publicRoot;
  process.env.COGORE_CONTENT_PACKS_DIR = join(publicRoot, "packs");
  expect(challengePageImage("fr", "work-queue").path).toBe(imagePath);
  writeFileSync(uiPath, '{"challenge.world":"Autre monde"}');
  expect(() => challengePageImage("fr", "work-queue")).toThrow("current source");
  writeFileSync(uiPath, '{"challenge.world":"Monde"}');
  record.challengeSources.uiSha256 = { fr: "" };
  writeFileSync(recordPath, JSON.stringify(record));
  expect(() => challengePageImage("fr", "work-queue")).toThrow("current source");
});
