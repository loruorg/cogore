// biome-ignore-all lint/suspicious/noUndeclaredEnvVars: This build tool runs the local renderer.

import { execFile } from "node:child_process";
import { createHash } from "node:crypto";
import { mkdir, mkdtemp, readFile, rm, writeFile } from "node:fs/promises";
import path from "node:path";
import { fileURLToPath } from "node:url";
import { promisify } from "node:util";

import { challengeImageScope } from "./challenge-image-scope.mjs";
import { readChallengeImageInputs } from "./challenge-seo-images.mjs";
import { cardMark } from "./mark-assets.mjs";
import { renderPageImageBatches } from "./page-image-batches.mjs";
import { publishPageImageSet } from "./page-image-publication.mjs";

const execute = promisify(execFile);
const root = fileURLToPath(new URL("../", import.meta.url));
const publicRoot = path.resolve(root, process.env.COGORE_WEB_PUBLIC_DIR ?? "apps/web/public");
const contentRoot = path.resolve(
  root,
  process.env.COGORE_CONTENT_PACKS_DIR ?? path.join(publicRoot, "packs"),
);
const hash = (bytes) => createHash("sha256").update(bytes).digest("hex");
const renderer = process.env.COGORE_PAGE_IMAGE_BINARY;
const rendererHash = process.env.COGORE_PAGE_IMAGE_SHA256;
if (renderer || rendererHash) {
  if (
    !renderer ||
    !path.isAbsolute(renderer) ||
    !/^[a-f0-9]{64}$/.test(rendererHash ?? "") ||
    hash(await readFile(renderer)) !== rendererHash
  )
    throw new Error("The explicit page renderer needs an absolute path and its exact SHA-256.");
}
// A stale SVG would make link previews differ from the site even with a fresh renderer.
const jay = await readFile(path.join(root, "crates/render/src/jay.svg"), "utf8");
if (jay.trim() !== cardMark)
  throw new Error(
    "The card logo has changed. Run node tools/mark-assets.mjs and rebuild the renderer.",
  );
const manifest = JSON.parse(await readFile(path.join(contentRoot, "manifest.json"), "utf8"));
const corePath = path.resolve(contentRoot, manifest.core.path);
if (!corePath.startsWith(contentRoot + path.sep))
  throw new Error("The core pack path is outside the content folder.");
const coreBytes = await readFile(corePath);
if (hash(coreBytes) !== manifest.core.sha256 || coreBytes.length !== manifest.core.bytes)
  throw new Error("The core pack does not match its manifest.");
const core = JSON.parse(coreBytes);
// Challenge pages ship only with PUBLIC_CHALLENGES=on, so only then do they need images.
// The other pages use checked pictures (tools/page-images.mjs).
const challengeInputs =
  process.env.PUBLIC_CHALLENGES === "on"
    ? await readChallengeImageInputs(
        root,
        contentRoot,
        core,
        manifest,
        challengeImageScope({ root, pack: contentRoot }),
      )
    : {
        cards: {},
        descriptions: {},
        metadataSha256: null,
        coreSha256: null,
        localeSha256: {},
        uiSha256: {},
      };
const { cards } = challengeInputs;
await mkdir(path.join(root, ".local"), { recursive: true });
// Compile the renderer first with no time limit. A cold target (a new clone, a catalog
// edit) can need more than the 240 s that each render batch below is allowed.
if (!renderer && Object.keys(cards).length)
  await execute(
    "cargo",
    [
      ...(process.env.COGORE_TEST_TOOLCHAIN ? [`+${process.env.COGORE_TEST_TOOLCHAIN}`] : []),
      "build",
      "--locked",
      "--quiet",
      "-p",
      "cogore-render",
      "--bin",
      "page-images",
    ],
    {
      cwd: root,
      env: { ...process.env, CARGO_BUILD_JOBS: process.env.CARGO_BUILD_JOBS ?? "2" },
      maxBuffer: 1_048_576,
    },
  );
const temporary = await mkdtemp(path.join(root, ".local/seo-images-"));
try {
  const input = path.join(temporary, "input.json");
  const stagedRoot = path.join(temporary, "images");
  const render = async (batch) => {
    await writeFile(input, JSON.stringify({ cards: batch }));
    const { stdout } = await execute(
      renderer ?? "cargo",
      renderer
        ? [input, stagedRoot]
        : [
            ...(process.env.COGORE_TEST_TOOLCHAIN ? [`+${process.env.COGORE_TEST_TOOLCHAIN}`] : []),
            "run",
            "--locked",
            "--quiet",
            "-p",
            "cogore-render",
            "--bin",
            "page-images",
            "--",
            input,
            stagedRoot,
          ],
      {
        cwd: root,
        env: { ...process.env, CARGO_BUILD_JOBS: process.env.CARGO_BUILD_JOBS ?? "2" },
        maxBuffer: 1_048_576,
        timeout: 240_000,
      },
    );
    return stdout;
  };
  const images = Object.keys(cards).length
    ? await renderPageImageBatches(Object.entries(cards), render)
    : {};
  if (Object.keys(images).sort().join() !== Object.keys(cards).sort().join())
    throw new Error("The page image set does not match the page metadata.");
  for (const [id, image] of Object.entries(images)) {
    if (!/^\/og\/board\/[a-f0-9]{64}\.png$/.test(image.path))
      throw new Error("The renderer returned an invalid page image path.");
    const bytes = await readFile(path.join(stagedRoot, image.path.slice(1)));
    if (
      bytes.toString("hex", 0, 8) !== "89504e470d0a1a0a" ||
      bytes.readUInt32BE(16) !== 1200 ||
      bytes.readUInt32BE(20) !== 630
    )
      throw new Error("A page image is not a 1200 by 630 PNG.");
    image.alt = challengeInputs.descriptions[id];
    image.sha256 = hash(bytes);
  }
  const record = {
    version: 1,
    contentVersion: manifest.contentVersion,
    challengeSources: {
      metadataSha256: challengeInputs.metadataSha256,
      coreSha256: challengeInputs.coreSha256,
      localeSha256: challengeInputs.localeSha256,
      uiSha256: challengeInputs.uiSha256,
    },
    images,
  };
  await publishPageImageSet(stagedRoot, publicRoot, record);
  console.log(`Built ${Object.keys(images).length} challenge images with bundled fonts.`);
} finally {
  await rm(temporary, { recursive: true, force: true });
}
