import { readFileSync } from "node:fs";
import { readFile, stat } from "node:fs/promises";
import { createServer } from "node:http";
import { createRequire } from "node:module";
import { extname, resolve, sep } from "node:path";
import { expect, type Locator, type Page } from "@playwright/test";
import type { ChallengeProgress } from "../../../apps/web/src/features/challenges/progress";
import type { BoardFile } from "../../../packages/board/src/doc/schema";
import type { Messages } from "../../../packages/i18n/src/index";
import type {
  BoardSnapshot,
  ChallengeSpec,
  ChallengeText,
} from "../../../packages/schema/src/index";

import { waitForControl, waitForSavedPage } from "./offline-origin";

const contentDirectory = process.env.COGORE_WORK_QUEUE_CONTENT_DIR;
export const queueContent = (path: string) =>
  JSON.parse(
    readFileSync(
      contentDirectory
        ? resolve(contentDirectory, path)
        : new URL(`../../../packages/content/${path}`, import.meta.url),
      "utf8",
    ),
  );
export const queueChallenge = queueContent("challenges/work-queue.json") as ChallengeSpec;
export const queueWords = (locale = "en") =>
  queueContent(`text/${locale}/challenges/work-queue.json`) as ChallengeText;
export const queueMessages = (locale = "en") =>
  JSON.parse(
    readFileSync(
      new URL(`../../../packages/i18n/messages/${locale}.json`, import.meta.url),
      "utf8",
    ),
  ) as Messages;
export function queueStage(words: ChallengeText, id: string) {
  const stage = words.stages[id];
  if (!stage) throw new Error(`The queue text has no stage ${id}.`);
  return stage;
}
export function queueHint(words: ChallengeText, id: string, tier: 1 | 2 | 3) {
  const hint = queueStage(words, id).hints[tier - 1];
  if (!hint) throw new Error(`The queue stage ${id} has no hint ${tier}.`);
  return hint;
}
export async function readQueueHints(page: Page, stage: string, count: 2 | 3) {
  const button = page.getByRole("button", { name: queueMessages()["play.hint"], exact: true });
  for (const tier of [1, 2, 3] as const) {
    await expect(button).toBeEnabled();
    // Returning from the board can put the brief under a sticky toolbar.
    await button.evaluate((element) =>
      element.scrollIntoView({ block: "center", behavior: "instant" }),
    );
    await button.click();
    await expect(page.locator(".challenge-hint-text")).toHaveText(
      queueHint(queueWords(), stage, tier),
    );
    if (tier === count) break;
  }
  if (count === 3) await expect(button).toBeDisabled();
}
export const queueFirstHint = (words: ChallengeText, id: string) => queueHint(words, id, 1);
export const queueReference = queueContent("challenges/work-queue.ref.json") as BoardSnapshot;
export const queueNaive = (stage: number) =>
  queueContent(`challenges/work-queue.s${stage}.naive.json`) as BoardSnapshot;
export const queueProps = (board: BoardSnapshot) => {
  const part = board.parts.find((part) => part.type === "queue.work");
  if (!part) throw new Error("The queue fixture has no queue part.");
  return part.props;
};
export type InputMethod = "keyboard" | "touch" | "pointer";
export async function activate(control: Locator, method: InputMethod = "pointer") {
  if (method === "keyboard") await control.press("Enter");
  else if (method === "touch") await control.tap();
  else await control.click();
}
export function queueUrl(path = "/c/work-queue") {
  return process.env.COGORE_WORK_QUEUE_URL
    ? new URL(path, process.env.COGORE_WORK_QUEUE_URL).href
    : path;
}
function queuePageLocale(page: Page) {
  const first = new URL(page.url()).pathname.split("/")[1] ?? "en";
  return ["fr", "de", "zh", "ja", "es", "pt", "ko", "it", "ru", "tr"].includes(first)
    ? first
    : "en";
}
export function queuePageMessages(page: Page) {
  return queueMessages(queuePageLocale(page));
}
const escaped = (value: string) => value.replace(/[.*+?^${}()|[\]\\]/g, "\\$&");
export async function openQueue(page: Page, path = "/c/work-queue", locale = "en") {
  await page.goto(queueUrl(path));
  await expect(
    page.getByRole("heading", { name: queueWords(locale).title, exact: true }),
  ).toBeVisible();
  await expect(page.locator(".challenge-overview > button")).toBeEnabled({ timeout: 30_000 });
}
export async function startQueue(page: Page, method: InputMethod = "pointer", locale = "en") {
  const messages = queueMessages(locale);
  const ready = new RegExp(
    `^${["challenge.start", "challenge.continue", "challenge.tryAnyway"]
      .map((key) => messages[key as keyof Messages].replace(/[.*+?^${}()|[\]\\]/g, "\\$&"))
      .join("$|^")}$`,
  );
  await activate(page.locator(".challenge-overview > button").filter({ hasText: ready }), method);
  await expect(
    page.getByRole("application", { name: messages["board.system"], exact: true }),
  ).toBeVisible({
    timeout: 30_000,
  });
  await expect(page.locator(".challenge-actions > .challenge-primary").first()).toBeEnabled();
}
export async function inspectQueue(page: Page, method: InputMethod = "pointer") {
  const messages = queuePageMessages(page);
  const plural = new Intl.PluralRules(queuePageLocale(page)).select(5);
  const connections = messages[`board.connections.${plural}` as keyof Messages];
  await activate(page.getByRole("button", { name: messages["board.parts"], exact: true }), method);
  await activate(
    page
      .getByRole("complementary", { name: messages["board.boardParts"], exact: true })
      .getByRole("button", {
        name: new RegExp(
          `^${escaped(messages["challenge.workQueue.queue"])}\\s*${escaped(connections.replace("{count}", "5"))}$`,
        ),
      }),
    method,
  );
  await activate(
    page.getByRole("button", { name: messages["board.inspect"], exact: true }),
    method,
  );
  return page.getByRole("complementary", { name: messages["board.inspector"], exact: true });
}
export async function changeQueue(
  page: Page,
  values: Record<string, unknown>,
  method: InputMethod = "pointer",
) {
  const panel = await inspectQueue(page, method);
  const messages = queuePageMessages(page);
  for (const [key, value] of Object.entries(values)) {
    const name = messages[`challenge.workQueue.${key}` as keyof Messages];
    if (typeof value === "number") {
      const field = panel.getByRole("spinbutton", { name, exact: true });
      await field.fill(String(value));
      await field.press("Tab");
      await expect(field).toHaveValue(String(value));
    } else if (typeof value === "boolean") {
      const field = panel.getByRole("checkbox", { name, exact: true });
      await field.setChecked(value);
      await expect(field).toBeChecked({ checked: value });
    } else if (typeof value === "string") {
      const field = panel.getByRole("combobox", { name, exact: true });
      await field.selectOption(value);
      await expect(field).toHaveValue(value);
    } else throw new Error(`Unexpected queue property ${name}.`);
  }
  await activate(
    panel.getByRole("button", { name: messages["board.closePanel"], exact: true }),
    method,
  );
}
export async function expectQueueProps(page: Page, values: Record<string, unknown>) {
  const panel = await inspectQueue(page);
  const messages = queuePageMessages(page);
  for (const [key, value] of Object.entries(values)) {
    const name = messages[`challenge.workQueue.${key}` as keyof Messages];
    if (typeof value === "boolean")
      await expect(panel.getByRole("checkbox", { name, exact: true })).toBeChecked({
        checked: value,
      });
    else
      await expect(
        panel.getByRole(typeof value === "number" ? "spinbutton" : "combobox", {
          name,
          exact: true,
        }),
      ).toHaveValue(String(value));
  }
  await panel.getByRole("button", { name: messages["board.closePanel"], exact: true }).click();
}
export async function exportQueueBoard(page: Page): Promise<BoardFile> {
  const messages = queuePageMessages(page);
  const button = page.getByRole("button", { name: messages["board.export"], exact: true });
  // File actions sit in the "Board file" menu. Open it when it is closed.
  if (!(await button.isVisible()))
    await page.locator(`summary[aria-label="${messages["board.fileMenu"]}"]`).click();
  const download = page.waitForEvent("download");
  await button.click();
  const file = await (await download).path();
  if (!file) throw new Error("The board export has no local file.");
  return JSON.parse(await readFile(file, "utf8")) as BoardFile;
}
export async function testQueue(
  page: Page,
  pass: boolean,
  locale = "en",
  method: InputMethod = "pointer",
  final = false,
) {
  const messages = queueMessages(locale);
  const button = page.getByRole("button", {
    name: messages[final ? "challenge.burnIn" : "challenge.submit"],
    exact: true,
  });
  await activate(button, method);
  await expect(page.locator(`.challenge-actions > output[data-pass="${pass}"]`)).toBeVisible({
    timeout: 30_000,
  });
  await expect(page.locator(".challenge-actions > .challenge-primary").first()).toBeEnabled();
  await expect(page.locator(".challenge-error")).toHaveCount(0);
}
export async function nextQueueStage(page: Page, locale = "en") {
  await page
    .getByRole("button", { name: queueMessages(locale)["challenge.nextStage"], exact: true })
    .click();
  await expect(page.locator(".challenge-actions > .challenge-primary").first()).toBeEnabled({
    timeout: 30_000,
  });
}
/** Earn each pass through the real UI and worker. Never insert a passing report. */
export async function passQueueStages(page: Page, count: number) {
  await changeQueue(page, queueProps(queueReference));
  for (let index = 0; index < count; index++) {
    await expect(page.locator(".challenge-stage h2")).toHaveText(
      queueStage(queueWords(), `s${index + 1}`).title,
    );
    await testQueue(page, true);
    await nextQueueStage(page);
  }
}

export interface ProgressRow {
  key: string;
  value: ChallengeProgress;
}
export async function progressRows(page: Page): Promise<ProgressRow[]> {
  return page.evaluate(async () => {
    const db = await new Promise<IDBDatabase>((resolve, reject) => {
      const open = indexedDB.open("cogore-challenges");
      open.onsuccess = () => resolve(open.result);
      open.onerror = () => reject(open.error);
    });
    try {
      return await new Promise<ProgressRow[]>((resolve, reject) => {
        const tx = db.transaction("progress", "readonly"),
          store = tx.objectStore("progress");
        const keys = store.getAllKeys(),
          values = store.getAll();
        tx.oncomplete = () =>
          resolve(
            values.result.map((value, index) => ({ key: String(keys.result[index]), value })),
          );
        tx.onabort = () => reject(tx.error);
        tx.onerror = () => reject(tx.error);
      });
    } finally {
      db.close();
    }
  });
}
export async function replaceProgress(
  page: Page,
  previousKey: string,
  next: { key: string; value: unknown },
) {
  await page.evaluate(
    async ({ previousKey, next }) => {
      const db = await new Promise<IDBDatabase>((resolve, reject) => {
        const open = indexedDB.open("cogore-challenges");
        open.onsuccess = () => resolve(open.result);
        open.onerror = () => reject(open.error);
      });
      try {
        await new Promise<void>((resolve, reject) => {
          const tx = db.transaction("progress", "readwrite"),
            store = tx.objectStore("progress");
          if (previousKey !== next.key) store.delete(previousKey);
          store.put(next.value, next.key);
          tx.oncomplete = () => resolve();
          tx.onabort = () => reject(tx.error);
          tx.onerror = () => reject(tx.error);
        });
      } finally {
        db.close();
      }
    },
    { previousKey, next },
  );
}

/** Corrupt the real saved draft after its page has closed the Yjs document. */
export async function corruptDraftHint(page: Page, progress: ChallengeProgress) {
  const name = `cogore:board:challenge:${progress.contentVersion}:${progress.attemptId}:s1`;
  const updates = await page.evaluate(async (name) => {
    const db = await new Promise<IDBDatabase>((resolve, reject) => {
      const request = indexedDB.open(name);
      request.onsuccess = () => resolve(request.result);
      request.onerror = () => reject(request.error);
    });
    try {
      return await new Promise<number[][]>((resolve, reject) => {
        const tx = db.transaction("updates", "readonly");
        const request = tx.objectStore("updates").getAll();
        tx.oncomplete = () => resolve(request.result.map((bytes: Uint8Array) => Array.from(bytes)));
        tx.onabort = () => reject(tx.error);
      });
    } finally {
      db.close();
    }
  }, name);
  type DraftDoc = {
    getMap(name: string): { set(key: string, value: number): void };
    destroy(): void;
  };
  const yjs = createRequire(new URL("../../../packages/board/package.json", import.meta.url))(
    "yjs",
  ) as {
    Doc: new () => DraftDoc;
    applyUpdate(doc: DraftDoc, bytes: Uint8Array): void;
    encodeStateAsUpdate(doc: DraftDoc): Uint8Array;
  };
  const doc = new yjs.Doc();
  let update: number[];
  try {
    for (const bytes of updates) yjs.applyUpdate(doc, new Uint8Array(bytes));
    doc.getMap("meta").set("hintTier", -1);
    update = Array.from(yjs.encodeStateAsUpdate(doc));
  } finally {
    doc.destroy();
  }
  await page.evaluate(
    async ({ name, update }) => {
      const db = await new Promise<IDBDatabase>((resolve, reject) => {
        const request = indexedDB.open(name);
        request.onsuccess = () => resolve(request.result);
        request.onerror = () => reject(request.error);
      });
      try {
        await new Promise<void>((resolve, reject) => {
          const tx = db.transaction("updates", "readwrite");
          const store = tx.objectStore("updates");
          store.clear();
          store.add(new Uint8Array(update));
          tx.oncomplete = () => resolve();
          tx.onabort = () => reject(tx.error);
        });
      } finally {
        db.close();
      }
    },
    { name, update },
  );
}

export async function waitForSavedQueue(page: Page) {
  await waitForControl(page);
  await waitForSavedPage(page);
}

/** Stop the actual origin for offline proof. The normal runner uses apps/web/dist. */
export async function queueOfflineOrigin(origin = process.env.COGORE_WORK_QUEUE_OFFLINE_ORIGIN) {
  const requested = origin ? new URL(origin) : undefined;
  if (
    requested &&
    (requested.protocol !== "http:" ||
      !["localhost", "127.0.0.1"].includes(requested.hostname) ||
      requested.pathname !== "/" ||
      requested.search ||
      requested.hash ||
      requested.username ||
      requested.password ||
      !requested.port ||
      Number(requested.port) < 1)
  ) {
    throw new Error("The queue offline origin must be an explicit loopback HTTP origin.");
  }
  const root = resolve(process.env.COGORE_WORK_QUEUE_DIST ?? "apps/web/dist");
  const mime: Record<string, string> = {
    ".html": "text/html",
    ".js": "text/javascript",
    ".css": "text/css",
    ".wasm": "application/wasm",
    ".json": "application/json",
    ".webmanifest": "application/manifest+json",
    ".svg": "image/svg+xml",
    ".woff2": "font/woff2",
    ".png": "image/png",
  };
  const server = createServer(async (request, response) => {
    try {
      const url = new URL(request.url ?? "/", "http://localhost");
      let file = resolve(root, `.${decodeURIComponent(url.pathname)}`);
      if (file !== root && !file.startsWith(root + sep)) {
        response.writeHead(403).end();
        return;
      }
      if (!(await stat(file).catch(() => null))?.isFile()) {
        file = (await stat(`${file}.html`).catch(() => null))?.isFile()
          ? `${file}.html`
          : resolve(file, "index.html");
      }
      const body = await readFile(file);
      response.writeHead(200, {
        "Content-Type": mime[extname(file)] ?? "application/octet-stream",
        "Cache-Control": "no-store",
      });
      response.end(body);
    } catch {
      response.writeHead(404).end();
    }
  });
  await new Promise<void>((resolve, reject) => {
    const ready = () => {
      server.removeListener("error", failed);
      resolve();
    };
    const failed = (error: Error) => {
      server.removeListener("listening", ready);
      server.close(() => {});
      server.closeAllConnections();
      reject(error);
    };
    server.once("error", failed);
    server.once("listening", ready);
    try {
      server.listen(requested ? Number(requested.port) : 0, "127.0.0.1");
    } catch (error) {
      server.removeListener("error", failed);
      failed(error instanceof Error ? error : new Error(String(error)));
    }
  });
  const address = server.address();
  if (!address || typeof address === "string")
    throw new Error("The offline proof origin did not start.");
  return {
    url: requested?.origin ?? `http://127.0.0.1:${address.port}`,
    stop: () =>
      new Promise<void>((resolve, reject) => {
        if (!server.listening) {
          resolve();
          return;
        }
        server.close((error) => (error ? reject(error) : resolve()));
        server.closeAllConnections();
      }),
  };
}
