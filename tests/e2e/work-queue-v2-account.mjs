import { createHash } from "node:crypto";
import { readFile, realpath } from "node:fs/promises";
import path from "node:path";
import { runWorkQueueAccount, workQueueProfiles } from "./work-queue-account.mjs";

const locales = ["en", "fr", "de", "zh", "ja", "es", "pt", "ko", "it", "ru", "tr"];
export const workQueueV2ContentFiles = [
  "challenges/work-queue.json",
  "challenges/work-queue.ref.json",
  "challenges/work-queue.alt.json",
  ...[1, 2, 3, 4, 5, 6].map((stage) => `challenges/work-queue.s${stage}.naive.json`),
  ...locales.map((locale) => `text/${locale}/challenges/work-queue.json`),
];

/** Metadata must pin the same checked content copy used for the private build. */
export async function verifyWorkQueueV2Content({ contentDirectory, contentFiles }) {
  if (typeof contentDirectory !== "string" || !path.isAbsolute(contentDirectory))
    throw Error("The V2 content directory must be absolute.");
  const local = await realpath(".local"),
    directory = await realpath(contentDirectory);
  if (!directory.startsWith(`${local}${path.sep}`))
    throw Error("The V2 content copy must stay in workspace .local.");
  if (!contentFiles || Object.keys(contentFiles).length !== workQueueV2ContentFiles.length)
    throw Error("V2 metadata must pin all 20 content files.");
  for (const file of workQueueV2ContentFiles) {
    const target = await realpath(path.join(directory, file));
    if (!target.startsWith(`${directory}${path.sep}`))
      throw Error("A V2 content file left its copy.");
    const bytes = await readFile(target);
    if (createHash("sha256").update(bytes).digest("hex") !== contentFiles[file])
      throw Error(`The checked V2 content changed: ${file}`);
  }
  const challenge = JSON.parse(
    await readFile(path.join(directory, workQueueV2ContentFiles[0]), "utf8"),
  );
  const levels = challenge.stages.map((stage) => stage.level);
  if (
    levels.length !== 6 ||
    !challenge.burnIn ||
    levels.some((level) => level.lab?.kind !== "workQueue" || level.lab.source.schema !== 2)
  )
    throw Error("V2 tests require six V2 stages and the final scenario.");
  return directory;
}

export function workQueueV2AccountBatches() {
  return workQueueProfiles.map((project) => ({
    project,
    group: "v2-account",
    grep: "V2 ",
    expected: 5,
    emailStarts: 7,
    fixture: null,
    testFile: "work-queue-v2-account.spec.ts",
  }));
}

export async function runWorkQueueV2Account(options, dependencies = {}) {
  const contentDirectory = await verifyWorkQueueV2Content(options);
  return runWorkQueueAccount(
    { ...options, contentDirectory, batches: workQueueV2AccountBatches() },
    dependencies,
  );
}
