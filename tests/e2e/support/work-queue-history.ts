import { createHash, randomUUID } from "node:crypto";
import { readFileSync } from "node:fs";
import { mkdtemp, rm } from "node:fs/promises";
import { tmpdir } from "node:os";
import { join, resolve } from "node:path";
import {
  type BrowserContext,
  chromium,
  expect,
  firefox,
  type Locator,
  type Page,
  type TestInfo,
  webkit,
} from "@playwright/test";
import { finishEmailSignIn, startEmail } from "./auth";
import { waitForControl } from "./offline-origin";

type Json = null | boolean | number | string | Json[] | { [key: string]: Json };
type Words = (key: string) => string;
type Descriptor = { sha256: string; bytes: number };
type Identity = { modelVersion: string; simVersion: string; contentVersion: string };
type RegistryEntry = {
  key: string;
  runtimeId: string;
  prefix: string;
  worker: string;
  core: string;
  resources: Record<string, Descriptor>;
  identity: Identity;
};
interface Metadata {
  schema: 1;
  site: string;
  api: string;
  controlUrl: string;
  archiveDirectory: string;
  archiveDescriptorSha256: string;
  registryFile: string;
  registrySha256: string;
  v1MessagesFile: string;
  v1MessagesSha256: string;
  historyMessagesDirectory: string;
  historyMessagesSha256: Record<string, string>;
}
export interface SavedProgress {
  schema: number;
  challengeId: string;
  contentVersion: string;
  simVersion: string;
  attemptId: string;
  revision: number;
  stages: Array<{ stageId: string; inputHash: string; report: { stars: number; pass: boolean } }>;
  burnIn: null | { board: Json; result: null | { inputHash: string; report: { pass: boolean } } };
}
interface AccountRow {
  ownerId: string;
  historical: boolean;
  progress: SavedProgress;
  receipts: Array<{ ordinal: number; runId: string; inputHash: string }>;
}
export type Stores = Record<string, Array<{ key: string; value: Json }>>;
export interface HistoryReply {
  ok: boolean;
  value?: {
    token: string;
    ownerGeneration: string;
    reportHash?: number[];
    view: { inputHash: string; result: { cursor: number; modelVersion: string } };
  };
  error?: string;
}
type Probe = {
  armHistory(): void;
  armFinal(seed: string): void;
  release(): number;
  snapshot(): {
    held: number;
    calls: Array<{ type: string; input: Json }>;
    replies: HistoryReply[];
    seeds: string[];
  };
};
const digest = (bytes: Uint8Array) => createHash("sha256").update(bytes).digest("hex");
function fileJson<T>(path: string, expectedHash?: string): T {
  const bytes = readFileSync(path);
  if (expectedHash && digest(bytes) !== expectedHash)
    throw new Error(`Changed fixture file: ${path}`);
  return JSON.parse(bytes.toString("utf8")) as T;
}
function readWords(path: string, expectedHash?: string): Words {
  const messages = fileJson<Record<string, string>>(path, expectedHash);
  return (key) => {
    const value = messages[key];
    if (typeof value !== "string" || !value) throw new Error(`Missing checked label: ${key}`);
    return value;
  };
}
function localUrl(raw: string): URL {
  const url = new URL(raw);
  if (
    url.protocol !== "http:" ||
    !["localhost", "127.0.0.1"].includes(url.hostname) ||
    url.username ||
    url.password
  )
    throw new Error("History tests need an owned local HTTP service.");
  return url;
}
export function historyFixture() {
  const path = process.env.WORK_QUEUE_HISTORY_METADATA;
  if (!path) throw new Error("WORK_QUEUE_HISTORY_METADATA is required.");
  const meta = fileJson<Metadata>(path);
  if (meta.schema !== 1) throw new Error("Unknown history test metadata.");
  for (const hash of [meta.archiveDescriptorSha256, meta.registrySha256, meta.v1MessagesSha256])
    expect(hash).toMatch(/^[a-f0-9]{64}$/);
  for (const url of [meta.site, meta.api, meta.controlUrl]) localUrl(url);
  const archive = fileJson<{
    bundleId: string;
    identity: Identity;
    resources: Record<string, Descriptor>;
  }>(join(meta.archiveDirectory, "bundle.json"), meta.archiveDescriptorSha256);
  const readArchive = <T>(relative: string): T => {
    const descriptor = archive.resources[relative];
    if (!descriptor || relative.includes("..") || relative.startsWith("/"))
      throw new Error("Unknown archive resource.");
    const bytes = readFileSync(join(meta.archiveDirectory, relative));
    expect(bytes.length).toBe(descriptor.bytes);
    expect(digest(bytes)).toBe(descriptor.sha256);
    return JSON.parse(bytes.toString("utf8")) as T;
  };
  const core = readArchive<{ challenges: Record<string, { spec: { burnIn: { seed: string } } }> }>(
    `packs/${archive.identity.contentVersion}/core.json`,
  );
  const reference = readArchive<{
    parts: Array<{ type: string; props: Record<string, string | boolean | number> }>;
  }>("packages/content/challenges/work-queue.ref.json");
  const queue = reference.parts.find((part) => part.type === "queue.work");
  const challenge = core.challenges["work-queue"];
  if (!queue || !challenge || archive.identity.modelVersion !== "work-queue/1")
    throw new Error("The frozen V1 design is absent.");
  const registry = fileJson<{ schema: number; version: string; entries: RegistryEntry[] }>(
    meta.registryFile,
    meta.registrySha256,
  );
  const entries = registry.entries.filter(
    (entry) =>
      entry.identity.contentVersion === archive.identity.contentVersion &&
      entry.identity.simVersion === archive.identity.simVersion,
  );
  expect(entries).toHaveLength(1);
  const entry = entries[0];
  if (!entry) throw new Error("No exact historical runtime.");
  return {
    meta,
    archive,
    entry,
    registryVersion: registry.version,
    props: queue.props,
    finalSeed: challenge.spec.burnIn.seed,
    oldWords: readWords(meta.v1MessagesFile, meta.v1MessagesSha256),
    words: (locale = "en") => {
      const expected = meta.historyMessagesSha256[locale];
      if (!expected || !/^[a-f0-9]{64}$/.test(expected))
        throw new Error("Missing checked history labels.");
      return readWords(join(meta.historyMessagesDirectory, `${locale}.json`), expected);
    },
    url: (path = "/c/work-queue") => new URL(path, meta.site).href,
  };
}
export type Fixture = ReturnType<typeof historyFixture>;
export type ControlAction =
  | "reset-v1"
  | "switch-v2"
  | "switch-v2-without-history"
  | "bump-v2-sw"
  | "origin-disconnect"
  | "origin-connect";
export async function control(f: Fixture, action: ControlAction) {
  const token = process.env.WORK_QUEUE_HISTORY_CONTROL_TOKEN;
  if (!token) throw new Error("The owned history controller token is absent.");
  const response = await fetch(f.meta.controlUrl, {
    method: "POST",
    headers: { "content-type": "application/json", authorization: `Bearer ${token}` },
    body: JSON.stringify({ action }),
    // An action can restart the API, and its start can take up to 120 s (work-queue-history-backend.mjs).
    signal: AbortSignal.timeout(300_000),
    redirect: "error",
  });
  expect(response.status, `Controller ${action}`).toBe(200);
  const result = (await response.json()) as {
    action: string;
    ready: boolean;
    state: "running" | "origin-disconnected";
    modelVersion?: string;
    registryVersion: string;
    generation: number;
    proof: {
      binarySha256: string;
      packSha256: string;
      shellSha256: string;
      archiveDescriptorSha256: string;
      registrySha256: string;
    };
  };
  expect(result.action).toBe(action);
  expect(result.ready).toBe(true);
  expect(Number.isSafeInteger(result.generation)).toBe(true);
  expect(result.state).toBe(action === "origin-disconnect" ? "origin-disconnected" : "running");
  for (const hash of [
    result.proof.binarySha256,
    result.proof.packSha256,
    result.proof.shellSha256,
    result.proof.archiveDescriptorSha256,
    result.proof.registrySha256,
  ])
    expect(hash).toMatch(/^[a-f0-9]{64}$/);
  expect(result.proof.archiveDescriptorSha256).toBe(f.meta.archiveDescriptorSha256);
  if (action === "reset-v1") expect(result.modelVersion).toBe("work-queue/1");
  if (action.startsWith("switch-v2")) expect(result.modelVersion).toBe("work-queue/2");
  if (action.startsWith("switch-v2") || action === "bump-v2-sw")
    expect(result.registryVersion).toMatch(/^[a-f0-9]{64}$/);
  return result;
}

/** Read existing stores only. A missing database is not created or upgraded. */
export async function stores(page: Page): Promise<Stores> {
  return page.evaluate(async () => {
    const result: Record<string, Array<{ key: string; value: Json }>> = {};
    for (const name of ["cogore-challenges", "cogore-local"]) {
      const db = await new Promise<IDBDatabase | null>((resolve, reject) => {
        const request = indexedDB.open(name);
        let missing = false;
        request.onupgradeneeded = () => {
          missing = true;
          request.transaction?.abort();
          request.result.close();
        };
        request.onerror = () => (missing ? resolve(null) : reject(request.error));
        request.onsuccess = () => resolve(request.result);
      });
      if (!db) continue;
      try {
        for (const storeName of Array.from(db.objectStoreNames)) {
          // The owner/consent and all challenge records are protected. Auth cache timing is unrelated.
          if (name === "cogore-local" && storeName !== "boardState") continue;
          const rows = await new Promise<Array<{ key: string; value: Json }>>((resolve, reject) => {
            const tx = db.transaction(storeName, "readonly"),
              store = tx.objectStore(storeName);
            const keys = store.getAllKeys(),
              values = store.getAll();
            tx.oncomplete = () =>
              resolve(
                values.result.map((value: Json, index) => ({
                  key: String(keys.result[index]),
                  value,
                })),
              );
            tx.onabort = () => reject(tx.error);
            tx.onerror = () => reject(tx.error);
          });
          result[`${name}/${storeName}`] =
            name === "cogore-local"
              ? rows.filter((row) => ["account", "signin-completion"].includes(row.key))
              : rows;
        }
      } finally {
        db.close();
      }
    }
    return result;
  });
}
export function savedProgress(
  snapshot: Stores,
  ownerId: string | null,
  identity: Identity,
): SavedProgress {
  const rows = snapshot[`cogore-challenges/${ownerId ? "accountAttempts" : "progress"}`] ?? [];
  const found = rows
    .map((row) =>
      ownerId
        ? (row.value as unknown as AccountRow)
        : { ownerId: null, progress: row.value as unknown as SavedProgress },
    )
    .filter(
      (row) =>
        row.ownerId === ownerId &&
        row.progress.contentVersion === identity.contentVersion &&
        row.progress.simVersion === identity.simVersion,
    );
  expect(found).toHaveLength(1);
  const progress = found[0]?.progress;
  if (!progress) throw new Error("The earned V1 progress is absent.");
  return progress;
}
export async function activate(control: Locator, info: TestInfo) {
  if (info.project.use.hasTouch) await control.tap();
  else {
    await control.focus();
    await control.press("Enter");
  }
}
export async function signIn(page: Page, f: Fixture) {
  const email = `history-${randomUUID()}@example.test`;
  await page.goto(f.url("/settings"));
  const result = await startEmail(page, email);
  await finishEmailSignIn(page, result.code);
  await expect(page.locator("#account")).toContainText(email);
  const me = await page.context().request.get(new URL("/v1/me", f.meta.api).href);
  expect(me.status()).toBe(200);
  const user = (await me.json()) as { id: string };
  expect(user.id).toMatch(/^[0-9a-f-]{36}$/);
  return user.id;
}
export async function signOut(page: Page, f: Fixture) {
  await page.goto(f.url("/settings"));
  await page.locator("#account").getByRole("button", { name: "Sign out", exact: true }).click();
  await expect(
    page.locator("#account").getByRole("button", { name: "Sign in", exact: true }),
  ).toBeVisible();
}

/** The reference supplies settings only. Every saved result comes from the real V1 worker. */
export async function earnV1(page: Page, f: Fixture, count: number, final = false) {
  const w = f.oldWords;
  await page.goto(f.url());
  await expect(page.locator(".challenge-overview > button")).toBeEnabled({ timeout: 30_000 });
  await page.locator(".challenge-overview > button").click();
  await expect(
    page.getByRole("application", { name: w("board.system"), exact: true }),
  ).toBeVisible();
  await page.getByRole("button", { name: w("board.parts"), exact: true }).click();
  await page
    .getByRole("complementary", { name: w("board.boardParts"), exact: true })
    .getByRole("button", { name: /^Work queue\s*5 connections$/ })
    .click();
  await page.getByRole("button", { name: w("board.inspect"), exact: true }).click();
  const panel = page.getByRole("complementary", { name: w("board.inspector"), exact: true });
  for (const [key, value] of Object.entries(f.props)) {
    const name = w(`challenge.workQueue.${key}`);
    if (!name) throw new Error(`Missing frozen control label ${key}.`);
    if (typeof value === "number") {
      const input = panel.getByRole("spinbutton", { name, exact: true });
      await input.fill(String(value));
      await input.press("Tab");
    } else if (typeof value === "boolean")
      await panel.getByRole("checkbox", { name, exact: true }).setChecked(value);
    else await panel.getByRole("combobox", { name, exact: true }).selectOption(value);
  }
  await panel.getByRole("button", { name: w("board.closePanel"), exact: true }).click();
  for (let ordinal = 1; ordinal <= count; ordinal++) {
    await page.getByRole("button", { name: w("challenge.submit"), exact: true }).click();
    await expect(page.locator('.challenge-actions > output[data-pass="true"]')).toBeVisible({
      timeout: 30_000,
    });
    await page.getByRole("button", { name: w("challenge.nextStage"), exact: true }).click();
    await expect(page.locator(".challenge-actions > .challenge-primary").first()).toBeEnabled();
  }
  if (final) {
    await page.getByRole("button", { name: w("challenge.burnIn"), exact: true }).click();
    await expect(page.locator('.challenge-actions > output[data-pass="true"]')).toBeVisible({
      timeout: 30_000,
    });
  }
}
/** Open a real current draft. It has no invented pass or report. */
export async function startCurrentGuestAttempt(page: Page, f: Fixture) {
  // The worker switch already reloaded this page with the current challenge.
  await expect(page).toHaveURL(f.url());
  await expect(page.locator(".challenge-overview > button")).toBeEnabled({ timeout: 30_000 });
  await page.locator(".challenge-overview > button").click();
  await expect(page.getByRole("application")).toBeVisible({ timeout: 30_000 });
  const rows = (await stores(page))["cogore-challenges/progress"] ?? [];
  const current = rows
    .map((row) => row.value as unknown as SavedProgress)
    .filter(
      (row) =>
        row.contentVersion !== f.archive.identity.contentVersion ||
        row.simVersion !== f.archive.identity.simVersion,
    );
  expect(current).toHaveLength(1);
  expect(current[0]?.stages).toEqual([]);
  expect(current[0]?.burnIn).toBeNull();
  await page.reload();
}
export async function waitSynced(page: Page, ownerId: string, count: number) {
  await expect
    .poll(
      async () => {
        const data = await stores(page);
        return (data["cogore-challenges/accountAttempts"] ?? [])
          .map((row) => row.value as unknown as AccountRow)
          .find((row) => row.ownerId === ownerId)?.receipts.length;
      },
      { timeout: 30_000 },
    )
    .toBe(count);
  expect((await stores(page))["cogore-challenges/envelopes"] ?? []).toEqual([]);
}
export async function replaceWorker(
  page: Page,
  f: Fixture,
  action: "switch-v2" | "switch-v2-without-history" | "bump-v2-sw",
) {
  // Finish the first install before the server starts serving a different shell.
  await waitForControl(page);
  const { registryVersion } = await control(f, action);
  if (action !== "switch-v2-without-history") expect(registryVersion).toBe(f.registryVersion);
  // Observe the same registration throughout the update. Both builds can share a registry.
  const update = await page.evaluateHandle(async () => {
    const registration = await navigator.serviceWorker.ready;
    const previous = navigator.serviceWorker.controller;
    if (!previous || previous !== registration.active)
      throw new Error("The current worker does not control the page.");
    await registration.update();
    return { registration, previous };
  });
  try {
    // Firefox can report a state change before registration.waiting is set.
    await expect
      .poll(
        () =>
          update.evaluate(({ registration, previous }) => ({
            current:
              registration.active === previous && navigator.serviceWorker.controller === previous,
            waiting: registration.waiting?.state,
            installing: registration.installing?.state,
          })),
        { timeout: 30_000 },
      )
      .toEqual({ current: true, waiting: "installed", installing: undefined });
    const replacement = await update.evaluateHandle(({ registration }) => {
      const worker = registration.waiting;
      if (worker?.state !== "installed") throw new Error("Missing installed update.");
      worker.postMessage({ type: "ACTIVATE_UPDATE" });
      return worker;
    });
    try {
      await expect
        .poll(
          () =>
            replacement.evaluate(
              (worker) =>
                worker.state === "activated" && worker === navigator.serviceWorker.controller,
            ),
          { timeout: 30_000 },
        )
        .toBe(true);
    } finally {
      await replacement.dispose();
    }
  } finally {
    await update.dispose();
  }
  await expect
    .poll(
      () =>
        page.evaluate(
          (version) =>
            new Promise<boolean>((resolve) => {
              const channel = new MessageChannel();
              const timer = setTimeout(() => {
                channel.port1.close();
                resolve(false);
              }, 500);
              channel.port1.onmessage = (event) => {
                clearTimeout(timer);
                channel.port1.close();
                resolve(event.data?.ok === true && event.data?.value?.version === version);
              };
              navigator.serviceWorker.controller?.postMessage(
                { type: "COGORE_HISTORY", action: "support", version, key: null },
                [channel.port2],
              );
            }),
          registryVersion,
        ),
      { timeout: 35_000 },
    )
    .toBe(true);
  await page.reload();
}
export async function openHistory(page: Page, f: Fixture, info: TestInfo, locale = "en") {
  const w = f.words(locale);
  const details = page.locator(".challenge-history");
  await expect(details.locator(".history-actions > button").first()).toBeEnabled({
    timeout: 30_000,
  });
  await activate(details.locator("summary").first(), info);
  await expect(details.getByText(w("history.readOnly"), { exact: true })).toBeVisible();
  // The list waits for the same owner lock as account progress.
  await expect(details.locator(".history-actions > button").first()).toBeEnabled({
    timeout: 30_000,
  });
  await expect(details.locator(".history-attempts > li")).toHaveCount(1);
  await activate(details.getByRole("button", { name: w("history.open"), exact: true }), info);
  await expect(details.locator(".history-record")).toBeVisible();
  return details;
}
export async function installHistory(page: Page, f: Fixture, locale = "en") {
  // Opening a saved record checks its cache before it enables the actions.
  await expect(page.locator(".history-actions > button").first()).toBeEnabled({
    timeout: 30_000,
  });
  const w = f.words(locale),
    save = page
      .locator(".history-record")
      .getByRole("button", { name: w("history.saveOffline"), exact: true });
  if (await save.isVisible()) await save.click();
  await expect(
    page
      .locator(".history-stages")
      .getByRole("button", { name: w("history.replay"), exact: true })
      .first(),
  ).toBeVisible({ timeout: 45_000 });
}
export async function replay(
  page: Page,
  f: Fixture,
  info: TestInfo,
  inputHash: string,
  ordinal = 1,
  locale = "en",
) {
  const w = f.words(locale);
  const rows =
    ordinal === 7
      ? page.locator(".history-final")
      : page.locator(".history-stages > li").nth(ordinal - 1);
  const before = (await probeSnapshot(page)).replies.length;
  await activate(rows.getByRole("button", { name: w("history.replay"), exact: true }), info);
  await expect(page.locator(".history-replay")).toBeVisible({ timeout: 30_000 });
  const reply = (await probeSnapshot(page)).replies
    .slice(before)
    .find((row) => row.ok && row.value?.reportHash);
  if (!reply?.value) throw new Error("The real history worker did not return its report identity.");
  expect(reply.value.view.inputHash).toBe(inputHash);
  expect(reply.value.view.result.modelVersion).toBe("work-queue/1");
  expect(reply.value.view.result.cursor).toBe(0);
  expect(reply.value.reportHash).toHaveLength(32);
  return reply.value;
}

/** Observe real workers; holding a reply changes only delivery time, never result bytes. */
export async function installProbe(context: BrowserContext) {
  await context.addInitScript(() => {
    const Native = Worker;
    const calls: Array<{ type: string; input: Json }> = [],
      replies: HistoryReply[] = [],
      seeds: string[] = [];
    const pending: Array<() => void> = [];
    let held = 0,
      holdHistory = false,
      finalSeed: string | null = null;
    Object.assign(globalThis, {
      historyE2E: {
        armHistory: () => {
          holdHistory = true;
        },
        armFinal: (seed: string) => {
          finalSeed = seed;
        },
        release: () => {
          holdHistory = false;
          finalSeed = null;
          const heldReplies = pending.splice(0);
          for (const send of heldReplies) send();
          return heldReplies.length;
        },
        snapshot: () => ({ held, calls, replies, seeds }),
      } satisfies Probe,
    });
    globalThis.Worker = class extends Native {
      private seed = "";
      private readonly finalCalls = new Set<string>();
      constructor(url: string | URL, options?: WorkerOptions) {
        super(url, options);
        const historical = options?.name === "cogore-v1-history";
        this.addEventListener("message", (event) => {
          const id = event.data?.id;
          const shouldHold = (historical && holdHistory) || this.finalCalls.delete(String(id));
          if (historical) replies.push(structuredClone(event.data) as HistoryReply);
          if (shouldHold) {
            event.stopImmediatePropagation();
            held++;
            // An account change terminates the worker. Keep the reply and its original
            // handler alive so WebKit need not dispatch an event on a terminated worker.
            const reply = new MessageEvent("message", { data: structuredClone(event.data) });
            const handler = this.onmessage;
            if (historical && handler) pending.push(() => handler.call(this, reply));
            else pending.push(() => this.dispatchEvent(reply));
          }
        });
      }
      postMessage(message: unknown, options?: Transferable[] | StructuredSerializeOptions) {
        const call = message as {
          id?: string;
          type?: string;
          input?: Json;
          path?: string[];
          argumentList?: Array<{ value?: { seed?: string } }>;
        };
        if (["open", "command", "close"].includes(call.type ?? ""))
          calls.push({ type: String(call.type), input: structuredClone(call.input ?? null) });
        if (call.type === "APPLY") {
          if (call.path?.[0] === "load") this.seed = call.argumentList?.[0]?.value?.seed ?? "";
          if (call.path?.[0] === "run") seeds.push(this.seed);
          if (call.path?.[0] === "queueFinish" && this.seed === finalSeed && call.id)
            this.finalCalls.add(call.id);
        }
        Reflect.apply(
          Native.prototype.postMessage,
          this,
          options === undefined ? [message] : [message, options],
        );
      }
    };
  });
}
export const probeSnapshot = (page: Page) =>
  page.evaluate(() => (globalThis as unknown as { historyE2E: Probe }).historyE2E.snapshot());
export const armFinal = (page: Page, seed: string) =>
  page.evaluate(
    (seed) => (globalThis as unknown as { historyE2E: Probe }).historyE2E.armFinal(seed),
    seed,
  );
export const armHistory = (page: Page) =>
  page.evaluate(() => (globalThis as unknown as { historyE2E: Probe }).historyE2E.armHistory());
export async function releaseReplies(page: Page) {
  await expect(page.locator(".history-record")).toHaveCount(0);
  const delivered = await page.evaluate(() =>
    (globalThis as unknown as { historyE2E: Probe }).historyE2E.release(),
  );
  expect(delivered).toBeGreaterThan(0);
}

export function recordMutations(context: BrowserContext) {
  const requests: string[] = [];
  const listener = (request: import("@playwright/test").Request) => {
    if (
      !/^(GET|HEAD|OPTIONS)$/.test(request.method()) &&
      /\/v1\//.test(new URL(request.url()).pathname)
    )
      requests.push(`${request.method()} ${new URL(request.url()).pathname}`);
  };
  context.on("request", listener);
  return { requests, stop: () => context.off("request", listener) };
}
export async function corruptCache(page: Page, entry: RegistryEntry, kind: "partial" | "poisoned") {
  await page.evaluate(
    async ({ entry, kind }) => {
      const cache = await caches.open("cogore-queue-history-v1");
      const url = new URL(entry.prefix + entry.worker, location.origin).href;
      if (kind === "partial") {
        if (!(await cache.delete(url))) throw new Error("The checked worker entry is absent.");
      } else {
        const previous = await cache.match(url);
        if (!previous) throw new Error("The checked worker entry is absent.");
        const bytes = new Uint8Array(await previous.arrayBuffer());
        bytes[0] = (bytes[0] ?? 0) ^ 1;
        await cache.put(url, new Response(bytes, { headers: previous.headers }));
      }
    },
    { entry, kind },
  );
}
export async function persistentBrowser(info: TestInfo) {
  const directory = await mkdtemp(join(tmpdir(), "cogore-history-profile-"));
  const kind =
    info.project.use.browserName ??
    (info.project.name.includes("firefox")
      ? "firefox"
      : info.project.name.includes("webkit")
        ? "webkit"
        : "chromium");
  const type = { chromium, firefox, webkit }[kind];
  let current: BrowserContext | undefined;
  const open = async () => {
    if (current) throw new Error("Close the old browser before cold restart.");
    current = await type.launchPersistentContext(directory, {
      headless: true,
      viewport: info.project.name.startsWith("mobile")
        ? { width: 390, height: 844 }
        : { width: 1440, height: 900 },
      hasTouch: info.project.use.hasTouch ?? false,
      isMobile: info.project.use.isMobile ?? false,
      ...(info.project.use.userAgent ? { userAgent: info.project.use.userAgent } : {}),
      serviceWorkers: "allow",
    });
    await installProbe(current);
    return current;
  };
  const close = async () => {
    const old = current;
    current = undefined;
    if (old) await old.close();
  };
  return {
    open,
    close,
    directory: resolve(directory),
    dispose: async () => {
      await close();
      await rm(directory, { recursive: true, force: true });
    },
  };
}
