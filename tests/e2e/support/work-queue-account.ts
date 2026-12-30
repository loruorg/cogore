import { randomUUID } from "node:crypto";
import {
  type APIResponse,
  type Browser,
  type BrowserContext,
  type BrowserContextOptions,
  expect,
  type Page,
  type Request,
  type TestInfo,
} from "@playwright/test";
import type {
  AccountAttempt,
  ActiveAttempt,
  Envelope,
  GuestConsent,
} from "../../../apps/web/src/features/challenges/account/types";
import type { components } from "../../../packages/api-client/src/generated";
import { enterCode, startEmail } from "./auth";
import {
  changeQueue,
  nextQueueStage,
  queueProps,
  queueReference,
  queueStage,
  queueUrl,
  queueWords,
  testQueue,
} from "./work-queue";

type ApiTypes = components["schemas"];

export function queueApiUrl(path: string) {
  const origin = process.env.COGORE_WORK_QUEUE_API_URL ?? "http://localhost:8081";
  const url = new URL(path, origin);
  if (url.protocol !== "http:" || !["localhost", "127.0.0.1"].includes(url.hostname))
    throw new Error("Queue account tests require the local HTTP API.");
  return url.href;
}

export async function queueAccountUser(context: BrowserContext) {
  const response = await context.request.get(queueApiUrl("/v1/me"));
  expect(response.status()).toBe(200);
  const user = (await response.json()) as ApiTypes["User"];
  expect(user.id).toMatch(/^[0-9a-f-]{36}$/);
  return user;
}

export async function serverQueueProgress(context: BrowserContext, attemptId?: string) {
  const query = attemptId ? `?attemptId=${encodeURIComponent(attemptId)}` : "";
  const response = await context.request.get(queueApiUrl(`/v1/me/challenges/work-queue${query}`));
  expect(response.status()).toBe(200);
  expect(response.headers()["cache-control"]).toContain("no-store");
  return (await response.json()) as ApiTypes["ChallengeProgress"] | null;
}

export async function serverQueueReplay(context: BrowserContext, runId: string) {
  const response = await context.request.get(queueApiUrl(`/v1/runs/${runId}/ghost`));
  expect(response.status()).toBe(200);
  expect(response.headers()["cache-control"]).toContain("no-store");
  const replay = (await response.json()) as ApiTypes["ChallengeReplay"];
  expect(replay.runId).toBe(runId);
  expect(replay.levelRef).toMatch(/^challenge:work-queue:/);
  expect(replay.verified).toBe(true);
  return replay;
}

/** Uses the real local email provider. The caller must choose consent when shown. */
export async function beginQueueSignIn(page: Page, email = `queue-${randomUUID()}@example.test`) {
  await page.goto(queueUrl("/settings"));
  const signIn = await startEmail(page, email);
  await enterCode(page, signIn.code);
  await expect(signIn.sheet).not.toBeVisible();
  return { email, choice: page.getByRole("dialog", { name: "Keep your progress", exact: true }) };
}

export async function chooseQueueConsent(page: Page, keep: boolean, email: string) {
  const choice = page.getByRole("dialog", { name: "Keep your progress", exact: true });
  await expect(choice).toBeVisible();
  await choice
    .getByRole("button", {
      name: keep ? "Keep progress in this account" : "Keep this device only",
      exact: true,
    })
    .click();
  await expect(choice).not.toBeVisible();
  await expect(page.locator("#account")).toContainText(email);
  return queueAccountUser(page.context());
}

export async function signInQueueWithoutGuestWork(page: Page, email?: string) {
  const signIn = await beginQueueSignIn(page, email);
  await expect(page.locator("#account")).toContainText(signIn.email);
  await expect(signIn.choice).not.toBeVisible();
  return { user: await queueAccountUser(page.context()), email: signIn.email };
}

export async function syncQueueAccount(page: Page) {
  await page.getByRole("button", { name: "Sync progress", exact: true }).click();
}

export async function signOutQueueAccount(page: Page) {
  await page.goto(queueUrl("/settings"));
  await page.locator("#account").getByRole("button", { name: "Sign out", exact: true }).click();
  await expect(
    page.locator("#account").getByRole("button", { name: "Sign in", exact: true }),
  ).toBeVisible();
}

export async function waitQueueSynced(page: Page, count: number) {
  await expect
    .poll(
      async () => {
        const rows = await queueAccountRows(page);
        const active = rows.accountActive[0];
        return rows.accountAttempts.find((row) => row.progress.attemptId === active?.attemptId)
          ?.receipts.length;
      },
      { timeout: 30_000 },
    )
    .toBe(count);
  await expect(page.locator('[data-challenge-sync="synced"]')).toBeVisible();
}

export function queueGate() {
  let release = () => {};
  const promise = new Promise<void>((resolve) => {
    release = resolve;
  });
  return { promise, release };
}

/** Delay delivery of real WASM results. The result bytes are never changed. */
export async function holdQueueWorkerReplies(
  page: Page,
  options: { initiallyHeld?: boolean; seed?: string } = {},
) {
  await page.addInitScript(
    ({ initiallyHeld, seed }) => {
      const Original = Worker;
      const state = {
        held: 0,
        released: !initiallyHeld,
        runSeeds: [] as string[],
        replies: [] as Array<() => void>,
      };
      Object.assign(globalThis, {
        queueWorkerHold: {
          count: () => state.held,
          arm: () => {
            state.released = false;
          },
          runSeeds: () => state.runSeeds,
          release: () => {
            state.released = true;
            for (const send of state.replies.splice(0)) send();
          },
        },
      });
      globalThis.Worker = class extends Original {
        private readonly finishes = new Set<string>();
        private sourceSeed = "";
        constructor(url: string | URL, options?: WorkerOptions) {
          super(url, options);
          this.addEventListener("message", (event: MessageEvent) => {
            const reply = event.data as { id?: string };
            if (reply?.id && this.finishes.delete(reply.id) && !state.released) {
              event.stopImmediatePropagation();
              state.held++;
              state.replies.push(() =>
                this.dispatchEvent(new MessageEvent("message", { data: event.data })),
              );
            }
          });
        }
        postMessage(message: unknown, options?: Transferable[] | StructuredSerializeOptions) {
          const call = message as {
            id?: string;
            type?: string;
            path?: string[];
            argumentList?: Array<{ value?: { seed?: string } }>;
          };
          if (call.type === "APPLY") {
            if (call.path?.[0] === "load")
              this.sourceSeed = call.argumentList?.[0]?.value?.seed ?? "";
            if (call.path?.[0] === "run") state.runSeeds.push(this.sourceSeed);
            if (
              call.id &&
              call.path?.[0] === "queueFinish" &&
              (seed === null || seed === this.sourceSeed)
            )
              this.finishes.add(call.id);
          }
          Reflect.apply(
            Original.prototype.postMessage,
            this,
            options === undefined ? [message] : [message, options],
          );
        }
      };
    },
    { initiallyHeld: options.initiallyHeld ?? true, seed: options.seed ?? null },
  );
  return {
    count: () =>
      page.evaluate(() =>
        (globalThis as unknown as { queueWorkerHold: { count(): number } }).queueWorkerHold.count(),
      ),
    arm: () =>
      page.evaluate(() =>
        (globalThis as unknown as { queueWorkerHold: { arm(): void } }).queueWorkerHold.arm(),
      ),
    runSeeds: () =>
      page.evaluate(() =>
        (
          globalThis as unknown as { queueWorkerHold: { runSeeds(): string[] } }
        ).queueWorkerHold.runSeeds(),
      ),
    release: () =>
      page.evaluate(() =>
        (
          globalThis as unknown as { queueWorkerHold: { release(): void } }
        ).queueWorkerHold.release(),
      ),
  };
}

export async function passAccountQueueStages(page: Page, first: number, last: number) {
  await changeQueue(page, queueProps(queueReference));
  for (let ordinal = first; ordinal <= last; ordinal++) {
    await expect(page.locator(".challenge-stage h2")).toHaveText(
      queueStage(queueWords(), `s${ordinal}`).title,
    );
    await testQueue(page, true);
    await nextQueueStage(page);
  }
}

export async function queueAccountRows(page: Page) {
  return await page.evaluate(async () => {
    const db = await new Promise<IDBDatabase>((resolve, reject) => {
      const request = indexedDB.open("cogore-challenges");
      request.onsuccess = () => resolve(request.result);
      request.onerror = () => reject(request.error);
    });
    try {
      const names = ["accountAttempts", "accountActive", "envelopes", "guestConsent"];
      for (const name of names)
        if (!db.objectStoreNames.contains(name)) throw new Error(`Missing account store ${name}.`);
      return await new Promise<{
        accountAttempts: AccountAttempt[];
        accountActive: ActiveAttempt[];
        envelopes: Envelope[];
        guestConsent: GuestConsent[];
      }>((resolve, reject) => {
        const tx = db.transaction(names, "readonly");
        const attempts = tx.objectStore("accountAttempts").getAll();
        const active = tx.objectStore("accountActive").getAll();
        const envelopes = tx.objectStore("envelopes").getAll();
        const consent = tx.objectStore("guestConsent").getAll();
        tx.oncomplete = () =>
          resolve({
            accountAttempts: attempts.result,
            accountActive: active.result,
            envelopes: envelopes.result,
            guestConsent: consent.result,
          });
        tx.onabort = () => reject(tx.error);
      });
    } finally {
      db.close();
    }
  });
}

/** History markers may change. Accepted inputs, reports, receipts and pointers may not. */
export function queueAccountEvidence(rows: Awaited<ReturnType<typeof queueAccountRows>>) {
  return {
    active: rows.accountActive,
    attempts: rows.accountAttempts.map(({ ownerId, guestAttemptId, progress, receipts }) => ({
      ownerId,
      guestAttemptId,
      progress,
      receipts,
    })),
  };
}

// Playwright blocks registration for these request interception tests. Expose the
// browser's unsupported state so registration cannot raise a false failure behind a modal.
export async function withoutQueueServiceWorker(context: BrowserContext) {
  await context.addInitScript(() => {
    Reflect.deleteProperty(Object.getPrototypeOf(navigator), "serviceWorker");
  });
}

export async function newQueueAccountDevice(
  browser: Browser,
  info: TestInfo,
  context?: BrowserContext,
) {
  // Without a source context this is a fresh guest device. Account copies omit IndexedDB.
  const options: BrowserContextOptions = {
    ...(context ? { storageState: await context.storageState() } : {}),
    serviceWorkers: "block",
    baseURL: process.env.COGORE_WORK_QUEUE_URL ?? "http://localhost:4342",
  };
  for (const key of [
    "viewport",
    "deviceScaleFactor",
    "isMobile",
    "hasTouch",
    "userAgent",
    "colorScheme",
  ] as const) {
    const value = info.project.use[key];
    if (value !== undefined) Object.assign(options, { [key]: value });
  }
  const device = await browser.newContext(options);
  await withoutQueueServiceWorker(device);
  return device;
}

export interface QueueSubmission {
  key: string;
  attemptId: string;
  contentVersion: string;
  body: ApiTypes["RunRequest"];
}

export function queueSubmission(request: Request): QueueSubmission | null {
  if (request.method() !== "POST" || new URL(request.url()).pathname !== "/v1/runs") return null;
  const body = request.postDataJSON() as ApiTypes["RunRequest"];
  if (body.mode !== "challenge") return null;
  const headers = request.headers();
  return {
    key: headers["idempotency-key"] ?? "",
    attemptId: headers["challenge-attempt"] ?? "",
    contentVersion: headers["content-version"] ?? "",
    body,
  };
}

/** Wait for the server to accept the run, then hold the reply while the other tab acts. */
export async function holdQueueReply(
  context: BrowserContext,
  release: Promise<void>,
  kind: "stage" | "final",
) {
  let accept: (response: APIResponse) => void;
  const accepted = new Promise<APIResponse>((resolve) => {
    accept = resolve;
  });
  await context.route(queueApiUrl("/v1/runs"), async (route) => {
    const submission = queueSubmission(route.request());
    if (!submission || (kind === "final" && !submission.body.levelRef.endsWith(":burn-in")))
      return route.continue();
    const response = await route.fetch();
    expect(response.status()).toBe(201);
    accept(response);
    await release;
    await route.fulfill({ response });
  });
  return { accepted };
}

export function watchQueueSubmissions(context: BrowserContext) {
  const submissions: QueueSubmission[] = [];
  const listener = (request: Request) => {
    const value = queueSubmission(request);
    if (value) submissions.push(value);
  };
  context.on("request", listener);
  return { submissions, dispose: () => context.off("request", listener) };
}

export async function queueCampaignSnapshot(context: BrowserContext) {
  const user = await queueAccountUser(context);
  const response = await context.request.get(queueApiUrl("/v1/me/progress"));
  expect(response.status()).toBe(200);
  const progress = (await response.json()) as { entries: unknown[] };
  const progressionResponse = await context.request.get(queueApiUrl("/v1/me/progression"));
  expect(progressionResponse.status()).toBe(200);
  const progression = (await progressionResponse.json()) as ApiTypes["Progression"];
  return { xp: user.xp, entries: progress.entries, progression };
}
