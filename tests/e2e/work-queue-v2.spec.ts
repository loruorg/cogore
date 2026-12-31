import AxeBuilder from "@axe-core/playwright";
import { expect, type Locator, type Page, test } from "@playwright/test";
import type { BoardFile } from "../../packages/board/src/doc/schema";
import {
  type BoardSnapshot,
  LAB_ONLY_PARTS,
  type WorkQueueViewV2,
} from "../../packages/schema/src/index";
import type { WorkQueueReply } from "../../packages/sim/src/api";
import { houseThemes } from "../../packages/ui/src/themes";
import { addBoardPart, partsCatalog } from "./support/boards";
import { waitForControl } from "./support/offline-origin";
import {
  activate,
  exportQueueBoard,
  nextQueueStage,
  openQueue,
  progressRows,
  queueChallenge,
  queueContent,
  queueMessages,
  queueNaive,
  queueOfflineOrigin,
  queueReference,
  queueStage,
  queueUrl,
  queueWords,
  startQueue,
  testQueue,
  waitForSavedQueue,
} from "./support/work-queue";
import { connectQueueV2, importQueueV2, inspectQueueV2Part } from "./support/work-queue-v2";

const words = queueWords(),
  messages = queueMessages();
const alternative = queueContent("challenges/work-queue.alt.json") as BoardSnapshot;
const locales = ["en", "fr", "de", "zh", "ja", "es", "pt", "ko", "it", "ru", "tr"];
function required<T>(value: T | undefined | null, label: string): T {
  if (value == null) throw new Error(`Missing ${label}. Check the V2 queue fixture.`);
  return value;
}
async function reloadQueue(page: Page) {
  // Firefox can cancel a reload when the first service worker takes control.
  await waitForControl(page);
  await page.reload();
  await startQueue(page);
}
async function savedQueue(page: Page) {
  return required((await progressRows(page))[0], "saved queue progress").value;
}
const first = required(queueChallenge.stages[0], "first stage");
const source = first.level.lab;
if (source?.kind !== "workQueue" || source.source.schema !== 2)
  throw new Error("Build the V2 queue pack before running this suite.");
const inbox = source.source.bindings.queueId;

/** Observe actual Comlink replies without delaying or changing a worker message. */
async function observeQueueReplies(page: Page) {
  await page.addInitScript(() => {
    const Original = Worker;
    const replies: Array<{ method: string; value: unknown }> = [];
    Object.assign(globalThis, { queueObservedReplies: replies });
    globalThis.Worker = class extends Original {
      private calls = new Map<string, string>();
      constructor(url: string | URL, options?: WorkerOptions) {
        super(url, options);
        this.addEventListener("message", (event: MessageEvent) => {
          const reply = event.data as { id?: string; type?: string; value?: unknown };
          if (!reply?.id) return;
          const method = this.calls.get(reply.id);
          if (!method) return;
          this.calls.delete(reply.id);
          if (reply.type === "RAW") replies.push({ method, value: structuredClone(reply.value) });
        });
      }
      postMessage(message: unknown, options?: Transferable[] | StructuredSerializeOptions) {
        const call = message as { id?: string; type?: string; path?: string[] };
        const method = call.path?.[0];
        if (
          call.type === "APPLY" &&
          call.id &&
          method &&
          ["queueStart", "queueStep", "queueScrub", "queueFinish"].includes(method)
        )
          this.calls.set(call.id, method);
        Reflect.apply(
          Original.prototype.postMessage,
          this,
          options === undefined ? [message] : [message, options],
        );
      }
    };
  });
}

async function observedQueueReply(
  page: Page,
  method: string,
): Promise<{ epoch: number; view: WorkQueueViewV2 }> {
  const reply = await page.evaluate((selected) => {
    const rows = (
      globalThis as unknown as {
        queueObservedReplies: Array<{ method: string; value: unknown }>;
      }
    ).queueObservedReplies;
    return rows.filter((row) => row.method === selected).at(-1)?.value;
  }, method);
  expect(reply).toBeTruthy();
  const checked = reply as WorkQueueReply;
  expect(checked.view.result.modelVersion).toBe("work-queue/2");
  return checked as { epoch: number; view: WorkQueueViewV2 };
}

async function finishQueueView(page: Page): Promise<WorkQueueViewV2> {
  const count = () =>
    page.evaluate(
      () =>
        (
          globalThis as unknown as {
            queueObservedReplies: Array<{ method: string; value: unknown }>;
          }
        ).queueObservedReplies.filter((row) => row.method === "queueFinish").length,
    );
  const before = await count();
  const button = page.getByRole("button", { name: messages["challenge.finish"], exact: true });
  await button.click();
  await expect.poll(count).toBe(before + 1);
  await expect(button).toBeEnabled();
  return (await observedQueueReply(page, "queueFinish")).view;
}

async function importQueueFile(page: Page, file: BoardFile) {
  await page.getByLabel(messages["board.importFile"], { exact: true }).setInputFiles({
    name: "queue-boundary.cogore.json",
    mimeType: "application/json",
    buffer: Buffer.from(JSON.stringify(file)),
  });
}

test("V2 nonterminal scrub preserves the exact next worker event and visible state", async ({
  page,
  browser,
}) => {
  await observeQueueReplies(page);
  await openQueue(page);
  await startQueue(page);
  await importQueueV2(page, queueReference);
  const controlContext = await browser.newContext({
    baseURL: new URL(page.url()).origin,
    viewport: page.viewportSize() ?? { width: 390, height: 844 },
  });
  try {
    const control = await controlContext.newPage();
    await observeQueueReplies(control);
    await openQueue(control);
    await startQueue(control);
    await importQueueV2(control, queueReference);
    const step = (target: Page) =>
      target.getByRole("button", {
        name: messages["challenge.step"],
        exact: true,
      });
    const cursor = page.locator(".challenge-cursor input");
    for (let at = 1; at <= 3; at++) {
      for (const target of [page, control]) {
        await step(target).click();
        await expect(target.locator(".challenge-cursor input")).toHaveValue(String(at));
        await expect(step(target)).toBeEnabled();
      }
      expect((await observedQueueReply(page, "queueStep")).view).toEqual(
        (await observedQueueReply(control, "queueStep")).view,
      );
    }
    const before = (await observedQueueReply(page, "queueStep")).view;
    expect(before.result.stop).toBe("running");
    expect(before.result.cursor).toBe(3);
    await cursor.press("Home");
    await expect(cursor).toHaveValue("0");
    await expect(cursor).toBeEnabled();
    const initial = (await observedQueueReply(page, "queueScrub")).view;
    expect(initial).toEqual((await observedQueueReply(control, "queueStart")).view);
    await cursor.press("ArrowRight");
    await expect(cursor).toHaveValue("1");
    await expect(cursor).toBeEnabled();
    await cursor.press("ArrowRight");
    await expect(cursor).toHaveValue("2");
    await expect(cursor).toHaveAttribute("max", "3");
    await expect(cursor).toBeEnabled();
    expect((await observedQueueReply(page, "queueScrub")).view.result.cursor).toBe(2);
    for (const target of [control, page]) {
      await step(target).click();
      await expect(target.locator(".challenge-cursor input")).toHaveValue("4");
      await expect(step(target)).toBeEnabled();
      await expandQueueState(target);
    }
    const next = (await observedQueueReply(page, "queueStep")).view;
    const expected = (await observedQueueReply(control, "queueStep")).view;
    expect(next).toEqual(expected);
    expect(next.result.cursor).toBe(before.result.cursor + 1);
    expect(next.result.trace).toEqual([...before.result.trace, expected.result.trace.at(-1)]);
    expect(await page.locator(".queue-state-v2").innerText()).toBe(
      await control.locator(".queue-state-v2").innerText(),
    );
    expect((await progressRows(page))[0]?.value.stages).toHaveLength(0);
    expect((await progressRows(control))[0]?.value.stages).toHaveLength(0);
  } finally {
    await controlContext.close();
  }
});

test("V2 rejects imported foreign roles and invalid native routes then accepts a valid graph", async ({
  page,
}) => {
  await observeQueueReplies(page);
  await openQueue(page);
  await startQueue(page);
  await importQueueV2(page, queueReference);
  const valid = await exportQueueBoard(page);
  const expected = await finishQueueView(page);
  expect(expected.result.passed).toBe(true);
  const dispatcher = queueReference.parts.find((part) => part.type === "queue.dispatcher");
  const route = queueReference.connections.find((link) => link.from.port === "submit");
  if (!dispatcher || !route) throw new Error("The checked V2 fixture is incomplete.");
  const badRoles: BoardFile[] = [];
  for (const [id, type] of [
    [inbox, "queue.records"],
    [dispatcher.id, "cache.redis"],
    [dispatcher.id, "queue.unknown"],
  ] as const) {
    const changed = structuredClone(valid);
    required(changed.snapshot.nodes[id], "actor").type = type;
    badRoles.push(changed);
  }
  const sourceProperty = structuredClone(valid);
  required(sourceProperty.snapshot.nodes[inbox], "inbox").props.source = JSON.stringify({
    schema: 2,
    jobs: [],
  });
  badRoles.push(sourceProperty);
  for (const invalid of badRoles) {
    await importQueueFile(page, valid);
    await expect(page.locator(".board-status")).toHaveText(messages["board.imported"]);
    await importQueueFile(page, invalid);
    await expect(page.locator(".board-status")).not.toHaveText(messages["board.imported"]);
    expect((await exportQueueBoard(page)).snapshot).toEqual(valid.snapshot);
    expect(await finishQueueView(page)).toEqual(expected);
    expect((await progressRows(page))[0]?.value.stages).toHaveLength(0);
  }
  const badRoutes: BoardFile[] = [];
  for (const which of ["unknown-port", "wrong-role-port", "duplicate-output"] as const) {
    const changed = structuredClone(valid);
    const link = required(changed.snapshot.links[route.id], "submit link");
    if (which === "unknown-port") link.from.port = "caller-port";
    else if (which === "wrong-role-port") link.to = { node: dispatcher.id, port: "records" };
    else changed.snapshot.links.callerRoute1 = structuredClone(link);
    badRoutes.push(changed);
  }
  for (const invalid of badRoutes) {
    await importQueueFile(page, valid);
    await expect(page.locator(".board-status")).toHaveText(messages["board.imported"]);
    await importQueueFile(page, invalid);
    await expect(page.locator(".board-status")).not.toHaveText(messages["board.imported"]);
    expect((await exportQueueBoard(page)).snapshot).toEqual(valid.snapshot);
    await expect(
      page.getByRole("button", { name: messages["challenge.nextStage"], exact: true }),
    ).toHaveCount(0);
    expect((await progressRows(page))[0]?.value.stages).toHaveLength(0);
    await importQueueFile(page, valid);
    await expect(page.locator(".board-status")).toHaveText(messages["board.imported"]);
    expect(await finishQueueView(page)).toEqual(expected);
    expect((await progressRows(page))[0]?.value.stages).toHaveLength(0);
    expect((await exportQueueBoard(page)).snapshot).toEqual(valid.snapshot);
  }
  await testQueue(page, true);
  expect((await progressRows(page))[0]?.value.stages).toHaveLength(0);
  await nextQueueStage(page);
  await expect(page.locator(".challenge-stage h2")).toHaveText(queueStage(words, "s2").title);
  expect((await progressRows(page))[0]?.value.stages).toHaveLength(1);
});

test("V2 imported source metadata cannot replace the trusted workload or result identity", async ({
  page,
}) => {
  await observeQueueReplies(page);
  await openQueue(page);
  await startQueue(page);
  await importQueueV2(page, queueReference);
  const valid = await exportQueueBoard(page);
  const expected = await finishQueueView(page);
  expect(expected.result.trace.length).toBeGreaterThan(3);
  expect(expected.result.passed).toBe(true);
  const changed = structuredClone(valid);
  const forged = {
    schema: 2,
    jobs: ["caller-job"],
    operations: [],
    expected: { completed: ["caller-job"], deadLetters: [] },
    horizonMs: 0,
  };
  changed.snapshot.meta.source = forged;
  changed.snapshot.meta.lab = { kind: "workQueue", source: forged };
  changed.snapshot.meta.expected = forged.expected;
  await importQueueFile(page, changed);
  await expect(page.locator(".board-status")).toHaveText(messages["board.imported"]);
  expect((await exportQueueBoard(page)).snapshot.meta.source).toEqual(forged);
  const actual = await finishQueueView(page);
  expect(actual).toEqual(expected);
  expect((await progressRows(page))[0]?.value.stages).toHaveLength(0);
  expect(JSON.stringify(actual)).not.toContain("caller-job");
  await reloadQueue(page);
  expect(await finishQueueView(page)).toEqual(expected);
  expect((await progressRows(page))[0]?.value.stages).toHaveLength(0);
  await importQueueFile(page, valid);
  await expect(page.locator(".board-status")).toHaveText(messages["board.imported"]);
  await testQueue(page, true);
  expect((await progressRows(page))[0]?.value.stages).toHaveLength(0);
  await nextQueueStage(page);
  await expect(page.locator(".challenge-stage h2")).toHaveText(queueStage(words, "s2").title);
  expect((await progressRows(page))[0]?.value.stages).toHaveLength(1);
});

for (const [name, reference] of [
  ["central", queueReference],
  ["shared", alternative],
] as const) {
  test(`V2 ${name} design passes six real stages, carries exact graphs and freezes one final`, async ({
    page,
  }) => {
    test.setTimeout(180_000);
    const errors: string[] = [];
    page.on("pageerror", (error) => errors.push(error.message));
    await openQueue(page);
    await startQueue(page);
    for (let index = 1; index <= 6; index++) {
      await expect(page.locator(".challenge-stage h2")).toHaveText(
        queueStage(words, `s${index}`).title,
      );
      if (index > 1) {
        const carried = await exportQueueBoard(page);
        expect(Object.keys(carried.snapshot.links)).toHaveLength(reference.connections.length);
        expect(Object.keys(carried.snapshot.nodes)).toHaveLength(reference.parts.length);
      }
      await importQueueV2(page, queueNaive(index));
      await testQueue(page, false);
      await expect(
        page.getByRole("button", { name: messages["challenge.nextStage"], exact: true }),
      ).toHaveCount(0);
      await expect(page.locator(".queue-state-v2")).toBeVisible();
      await importQueueV2(page, reference);
      await testQueue(page, true);
      await nextQueueStage(page);
      const saved = required((await savedQueue(page)).stages[index - 1], "stage result");
      expect(saved.report.pass).toBe(true);
      expect(saved.inputHash).toMatch(/^[0-9a-f]{64}$/);
      expect(saved.board.connections.map((link) => [link.id, link.from, link.to])).toEqual(
        reference.connections
          .map((link) => [link.id, link.from, link.to])
          .sort((a, b) => String(a[0]).localeCompare(String(b[0]))),
      );
    }
    const panel = await inspectQueueV2Part(page, inbox);
    for (const field of await panel.locator("input, select").all())
      await expect(field).toBeDisabled();
    await panel.getByRole("button", { name: messages["board.closePanel"], exact: true }).click();
    await testQueue(page, true, "en", "pointer", true);
    const saved = await savedQueue(page);
    expect(saved.burnIn?.board).toEqual(required(saved.stages[5], "last stage").board);
    await reloadQueue(page);
    await page
      .getByRole("button", { name: messages["challenge.replay"], exact: true })
      .first()
      .click();
    await expect(page.locator('.challenge-actions > output[data-pass="true"]')).toBeVisible();
    expect(await savedQueue(page)).toEqual(saved);
    await page.goto(queueUrl("/challenges"));
    await expect(
      page.locator('[data-challenge="work-queue"] [data-challenge-final="passed"]'),
    ).toBeVisible({ timeout: 15_000 });
    await expect(
      page.locator(
        '[data-challenge="work-queue"] .challenge-stages > li[data-passed="true"]:not([data-final])',
      ),
    ).toHaveCount(6);
    expect(errors).toEqual([]);
  });
}

test("V2 graph is built with real part additions and explicit keyboard or touch port choices", async ({
  page,
  isMobile,
}) => {
  test.setTimeout(180_000);
  const method = isMobile ? "touch" : "keyboard";
  await openQueue(page);
  await startQueue(page);
  const given = structuredClone(first.level.given);
  given.connections = [];
  await importQueueV2(page, given);
  const actors = new Map(given.parts.map((part) => [part.id, part.id]));
  for (const part of queueReference.parts.filter((part) => !actors.has(part.id))) {
    await activate(
      page
        .locator(".board-bottom")
        .getByRole("button", { name: messages["board.addPart"], exact: true }),
      method,
    );
    const role = part.type === "queue.records" ? "store" : part.type.slice(6);
    const tray = page.getByRole("complementary", { name: messages["board.addPart"], exact: true });
    await activate(
      tray.getByRole("button", {
        name: messages[`challenge.workQueueV2.role.${role}` as keyof typeof messages],
        exact: true,
      }),
      method,
    );
    await activate(
      page
        .locator(".board-bottom")
        .getByRole("button", { name: messages["board.place"], exact: true }),
      method,
    );
    const board = await exportQueueBoard(page);
    const added = Object.entries(board.snapshot.nodes).find(
      ([id, node]) => node.type === part.type && ![...actors.values()].includes(id),
    );
    expect(added).toBeTruthy();
    actors.set(part.id, required(added, "placed actor")[0]);
  }
  for (const link of queueReference.connections)
    await connectQueueV2(
      page,
      required(actors.get(link.from.node), "link source"),
      required(actors.get(link.to.node), "link target"),
      link.from.port,
      link.to.port,
      method,
    );
  await testQueue(page, true);
  const exported = await exportQueueBoard(page);
  expect(Object.keys(exported.snapshot.links)).toHaveLength(queueReference.connections.length);
  expect(Object.keys(exported.snapshot.nodes)).toHaveLength(queueReference.parts.length);
});

test("V2 Inbox controls honor source limits, undo, redo and protected geometry", async ({
  page,
}) => {
  await openQueue(page);
  await startQueue(page);
  await importQueueV2(page, queueReference);
  const before = await exportQueueBoard(page),
    panel = await inspectQueueV2Part(page, inbox);
  await expect(
    panel.getByRole("textbox", { name: messages["board.partName"], exact: true }),
  ).toBeDisabled();
  await expect(
    panel.getByRole("button", { name: messages["board.deletePart"], exact: true }),
  ).toBeDisabled();
  await expect(
    panel.getByRole("button", { name: messages["board.duplicate"], exact: true }),
  ).toBeDisabled();
  await expect(panel.getByRole("spinbutton")).toHaveCount(2);
  const capacity = panel.getByRole("spinbutton", {
    name: messages["challenge.workQueueV2.control.capacityJobs"],
    exact: true,
  });
  await expect(capacity).toHaveAttribute("max", "8");
  await capacity.fill("7");
  await capacity.press("Tab");
  await expect(capacity).toHaveValue("7");
  await page.getByRole("button", { name: messages["board.undo"], exact: true }).click();
  await expect(capacity).toHaveValue("8");
  await page.getByRole("button", { name: messages["board.redo"], exact: true }).click();
  await expect(capacity).toHaveValue("7");
  await capacity.fill("1.5");
  await capacity.press("Tab");
  await expect(capacity).toHaveValue("7");
  await expect(page.locator(".board-status")).not.toHaveText(messages["board.savedLocal"]);
  await panel.getByRole("button", { name: messages["board.closePanel"], exact: true }).click();
  const after = await exportQueueBoard(page);
  expect({
    ...after.snapshot.nodes[inbox],
    props: required(before.snapshot.nodes[inbox], "inbox").props,
  }).toEqual(before.snapshot.nodes[inbox]);
});

test("V2 event replay shows complete receipt and closure fields without moving live time", async ({
  page,
}) => {
  test.setTimeout(180_000);
  await openQueue(page);
  await startQueue(page);
  for (let index = 0; index < 5; index++) {
    await importQueueV2(page, queueReference);
    await testQueue(page, true);
    await nextQueueStage(page);
  }
  await importQueueV2(page, queueReference);
  await testQueue(page, true);
  const state = page.locator(".queue-state-v2"),
    cursor = page.locator(".challenge-cursor input");
  const maximum = required(await cursor.getAttribute("max"), "cursor maximum");
  expect(Number(maximum)).toBeGreaterThan(1);
  await state.locator("details").evaluateAll((items) => {
    for (const node of items) (node as HTMLDetailsElement).open = true;
  });
  await expect(
    state.getByText(messages["challenge.workQueueV2.field.authority"], { exact: true }).first(),
  ).toBeVisible();
  await expect(
    state.getByText(messages["challenge.workQueueV2.field.generation"], { exact: true }).first(),
  ).toBeVisible();
  await expect(
    state.getByText(messages["challenge.workQueueV2.field.reason"], { exact: false }).first(),
  ).toBeVisible();
  await cursor.press("Home");
  await expect(cursor).toHaveValue("0");
  await expect(cursor).toBeEnabled();
  await cursor.press("ArrowRight");
  await expect(cursor).toHaveValue("1");
  await page.getByRole("button", { name: messages["challenge.step"], exact: true }).click();
  await expect(cursor).toHaveValue(maximum);
  expect((await savedQueue(page)).stages).toHaveLength(5);
});

test("V2 source-scoped palette, ports and state work in all locales and both house themes", async ({
  context,
}, info) => {
  test.setTimeout(240_000);
  for (const locale of locales)
    for (const theme of houseThemes) {
      const prefix = locale === "en" ? "" : `/${locale}`,
        text = queueMessages(locale);
      // Each layout needs a fresh document. An active worker can cancel a same-URL reload.
      const page = await context.newPage();
      await openQueue(page, `${prefix}/c/work-queue`, locale);
      await page.evaluate((id) => {
        document.documentElement.dataset.theme = id;
      }, theme.id);
      await startQueue(page, "pointer", locale);
      await page
        .locator(".board-bottom")
        .getByRole("button", { name: text["board.addPart"], exact: true })
        .click();
      const tray = page.getByRole("complementary", { name: text["board.addPart"], exact: true });
      for (const role of ["dispatcher", "store", "timer"] as const)
        await expect(
          tray.getByRole("button", {
            name: text[`challenge.workQueueV2.role.${role}`],
            exact: true,
          }),
        ).toBeVisible();
      for (const role of ["producer", "worker", "inbox"] as const)
        await expect(
          tray.getByRole("button", {
            name: text[`challenge.workQueueV2.role.${role}`],
            exact: true,
          }),
        ).toHaveCount(0);
      await expect(page.locator("body")).not.toContainText("challenge.workQueueV2.");
      expect(await page.evaluate(() => document.documentElement.scrollWidth <= innerWidth)).toBe(
        true,
      );
      const axe = await new AxeBuilder({ page }).include(".challenge-app").analyze();
      expect(axe.violations).toEqual([]);
      if (locale === "en")
        await page.screenshot({
          path: info.outputPath(`queue-v2-${theme.id}.png`),
          fullPage: true,
        });
      await page.close();
    }
});

test("V2 keeps accepted progress and executes the next native stage after its origin stops", async ({
  page,
  context,
  browserName,
}, info) => {
  test.setTimeout(120_000);
  const origin = await queueOfflineOrigin();
  const requests: string[] = [];
  const record = (request: { url(): string }) => {
    const url = new URL(request.url());
    if (["http:", "https:"].includes(url.protocol)) requests.push(url.origin + url.pathname);
  };
  try {
    await openQueue(page, `${origin.url}/c/work-queue`);
    await startQueue(page);
    await importQueueV2(page, queueReference);
    await testQueue(page, true);
    await nextQueueStage(page);
    await waitForSavedQueue(page);
    const saved = await savedQueue(page);
    await origin.stop();
    await expect(fetch(`${origin.url}/c/work-queue`)).rejects.toThrow();
    context.on("request", record);
    if (browserName !== "webkit") await context.setOffline(true);
    const response = await page.reload();
    expect(response?.fromServiceWorker()).toBe(true);
    await startQueue(page);
    expect(await savedQueue(page)).toEqual(saved);
    await testQueue(page, true);
    await nextQueueStage(page);
    expect((await savedQueue(page)).stages).toHaveLength(2);
    const packsOrigin = process.env.COGORE_WORK_QUEUE_PACKS_ORIGIN;
    if (packsOrigin) {
      expect(new URL(packsOrigin).origin).not.toBe(origin.url);
      expect(
        requests.filter((url) => new URL(url).origin === new URL(packsOrigin).origin),
        "Queue reload and execution must not use the live Path pack origin.",
      ).toEqual([]);
    }
    const modules = requests.filter((url) => /\.(?:m?js|wasm)$/u.test(new URL(url).pathname));
    expect(modules.length).toBeGreaterThan(0);
    expect(modules.every((url) => new URL(url).origin === origin.url)).toBe(true);
    await info.attach("queue-offline-request-origins", {
      body: JSON.stringify({ queueOrigin: origin.url, packsOrigin: packsOrigin ?? null, requests }),
      contentType: "application/json",
    });
  } finally {
    context.off("request", record);
    await context.setOffline(false);
    await origin.stop();
  }
});

test("V2 overview remains readable without JavaScript in all locales", async ({ browser }) => {
  for (const locale of locales)
    for (const theme of houseThemes) {
      const context = await browser.newContext({
        baseURL: process.env.COGORE_WORK_QUEUE_URL ?? "http://localhost:4342",
        javaScriptEnabled: false,
        colorScheme: theme.id === "oxblood" ? "dark" : "light",
        viewport: { width: 390, height: 844 },
      });
      try {
        const page = await context.newPage(),
          prefix = locale === "en" ? "" : `/${locale}`;
        await page.goto(queueUrl(`${prefix}/c/work-queue`));
        await expect(
          page.getByRole("heading", { name: queueWords(locale).title, exact: true }),
        ).toBeVisible();
        await expect(page.locator(".challenge-preview svg")).toBeVisible();
        await expect(page.locator(".challenge-overview")).toContainText(queueWords(locale).brief);
      } finally {
        await context.close();
      }
    }
});

async function inspectRoute(page: Page, id: string) {
  await page.getByRole("button", { name: messages["board.parts"], exact: true }).click();
  await page.locator(`[data-link-id="${id}"]`).click();
  const panel = page.getByRole("complementary", { name: messages["board.inspector"], exact: true });
  await expect(panel.locator(".queue-route-inspector")).toBeVisible();
  return panel;
}
async function closeInspector(panel: Locator) {
  await panel.getByRole("button", { name: messages["board.closePanel"], exact: true }).click();
}
async function expandQueueState(page: Page) {
  await page.locator(".queue-state-v2 details").evaluateAll((items) => {
    for (const item of items) (item as HTMLDetailsElement).open = true;
  });
}
async function receiptFields(receipt: Locator) {
  return receipt
    .locator(":scope > div")
    .evaluateAll((fields) =>
      Object.fromEntries(
        fields.map((field) => [
          field.querySelector("dt")?.textContent,
          field.querySelector("dd")?.textContent,
        ]),
      ),
    );
}
function expectedReceipt(
  worker: string,
  issuer: string,
  authority: string,
  job: string,
  attempt: number,
  generation: number,
  deadline: number,
) {
  return {
    [messages["challenge.workQueueV2.field.job"]]: job,
    [messages["challenge.workQueueV2.field.worker"]]: worker,
    [messages["challenge.workQueueV2.field.issuer"]]: issuer,
    [messages["challenge.workQueueV2.field.authority"]]: authority,
    [messages["challenge.workQueueV2.field.attempts"]]: String(attempt),
    [messages["challenge.workQueueV2.field.generation"]]: String(generation),
    [messages["challenge.workQueueV2.field.deadline"]]: `${deadline} ms`,
  };
}
async function traceSummary(page: Page, time: number, command: string, outcome: string) {
  const summaries: string[] = [];
  const tracePages = page.getByRole("combobox", { name: messages["challenge.trace"], exact: true });
  const pages = (await tracePages.count()) ? await tracePages.locator("option").count() : 1;
  for (let index = 0; index < pages; index++) {
    if (pages > 1) await tracePages.selectOption(String(index));
    summaries.push(...(await page.locator(".queue-route-event > summary").allTextContents()));
  }
  expect(
    summaries.some(
      (text) => text.startsWith(`${time} ms · `) && text.includes(` · ${command} · ${outcome}`),
    ),
  ).toBe(true);
}

test("V2 route cut and repair, graph undo and redo survive a real draft reload", async ({
  page,
}) => {
  await openQueue(page);
  await startQueue(page);
  await importQueueV2(page, queueReference);
  const route = queueReference.connections.find((link) => link.from.port === "submit");
  if (!route) throw new Error("The reference submit route is missing.");
  const original = await exportQueueBoard(page);
  let panel = await inspectRoute(page, route.id);
  await panel
    .getByRole("checkbox", { name: messages["board.connection.cut"], exact: true })
    .check();
  await closeInspector(panel);
  await testQueue(page, false);
  await expect(page.locator(".queue-witnesses")).toContainText(
    messages["lab.workQueueV2.witness.unrouted"],
  );
  await reloadQueue(page);
  expect((await exportQueueBoard(page)).snapshot.links[route.id]?.cut).toBe(true);
  panel = await inspectRoute(page, route.id);
  await panel
    .getByRole("checkbox", { name: messages["board.connection.cut"], exact: true })
    .uncheck();
  await closeInspector(panel);
  await testQueue(page, true);
  const repaired = await exportQueueBoard(page);
  expect(repaired.snapshot.links).toEqual({
    ...original.snapshot.links,
    [route.id]: { ...original.snapshot.links[route.id], cut: false },
  });
  panel = await inspectRoute(page, route.id);
  await panel
    .getByRole("button", { name: messages["board.connection.delete"], exact: true })
    .click();
  await closeInspector(panel);
  expect((await exportQueueBoard(page)).snapshot.links[route.id]).toBeUndefined();
  await page.getByRole("button", { name: messages["board.undo"], exact: true }).click();
  expect((await exportQueueBoard(page)).snapshot.links).toEqual(repaired.snapshot.links);
  await page.getByRole("button", { name: messages["board.redo"], exact: true }).click();
  expect((await exportQueueBoard(page)).snapshot.links[route.id]).toBeUndefined();
  await page.getByRole("button", { name: messages["board.undo"], exact: true }).click();
  await testQueue(page, true);
  await reloadQueue(page);
  expect((await exportQueueBoard(page)).snapshot.links).toEqual(repaired.snapshot.links);
  await testQueue(page, true);
});

test("V2 rejects malformed raw board files and recovers with a later valid native run", async ({
  page,
}) => {
  test.setTimeout(120_000);
  const errors: string[] = [];
  page.on("pageerror", (error) => errors.push(error.message));
  await openQueue(page);
  await startQueue(page);
  await importQueueV2(page, queueReference);
  const valid = await exportQueueBoard(page);
  const invalid = ["{", JSON.stringify({ ...valid, schema: 0 })];
  for (const value of [-1, 0, 1.5, 9, "3"]) {
    const file = structuredClone(valid),
      node = file.snapshot.nodes[inbox];
    if (!node) throw new Error("The Inbox fixture is missing.");
    node.props.capacityJobs = value;
    invalid.push(JSON.stringify(file));
  }
  const moved = structuredClone(valid),
    anchor = moved.snapshot.nodes[inbox];
  if (!anchor) throw new Error("The Inbox fixture is missing.");
  anchor.x += 1;
  invalid.push(JSON.stringify(moved));
  for (const text of invalid) {
    await importQueueV2(page, queueReference);
    await page.getByLabel(messages["board.importFile"], { exact: true }).setInputFiles({
      name: "invalid.cogore.json",
      mimeType: "application/json",
      buffer: Buffer.from(text),
    });
    await expect(page.locator(".board-status")).not.toHaveText(messages["board.imported"]);
    const after = await exportQueueBoard(page);
    expect(after.snapshot.nodes).toEqual(valid.snapshot.nodes);
    expect(after.snapshot.links).toEqual(valid.snapshot.links);
    await importQueueV2(page, queueReference);
    await testQueue(page, true);
    expect((await progressRows(page))[0]?.value.stages).toHaveLength(0);
  }
  expect(errors).toEqual([]);
});

test("V2 capacity two passes six stages but fails the frozen final; a new capacity three design passes", async ({
  page,
}) => {
  test.setTimeout(240_000);
  await openQueue(page);
  await startQueue(page);
  let failedAttempt = "";
  for (const capacity of [2, 3]) {
    for (let index = 1; index <= 6; index++) {
      await expect(page.locator(".challenge-stage h2")).toHaveText(
        queueStage(words, `s${index}`).title,
      );
      if (index === 1) {
        await importQueueV2(page, queueReference);
        const panel = await inspectQueueV2Part(page, inbox);
        const field = panel.getByRole("spinbutton", {
          name: messages["challenge.workQueueV2.control.capacityJobs"],
          exact: true,
        });
        await field.fill(String(capacity));
        await field.press("Tab");
        await expect(field).toHaveValue(String(capacity));
        await closeInspector(panel);
      }
      expect((await exportQueueBoard(page)).snapshot.nodes[inbox]?.props.capacityJobs).toBe(
        capacity,
      );
      await testQueue(page, true);
      await nextQueueStage(page);
    }
    const before = (await progressRows(page))[0]?.value;
    if (!before) throw new Error("The accepted six-stage attempt is missing.");
    await testQueue(page, capacity === 3, "en", "pointer", true);
    const saved = (await progressRows(page))[0]?.value;
    expect(saved?.burnIn?.board).toEqual(before.stages[5]?.board);
    expect(saved?.burnIn?.result?.report.pass).toBe(capacity === 3);
    await reloadQueue(page);
    expect((await progressRows(page))[0]?.value).toEqual(saved);
    const panel = await inspectQueueV2Part(page, inbox);
    await expect(
      panel.getByRole("spinbutton", {
        name: messages["challenge.workQueueV2.control.capacityJobs"],
        exact: true,
      }),
    ).toBeDisabled();
    await closeInspector(panel);
    if (capacity === 2) {
      failedAttempt = saved?.attemptId ?? "";
      await page.getByRole("button", { name: messages["challenge.restart"], exact: true }).click();
      await expect(page.locator(".challenge-stage h2")).toHaveText(queueStage(words, "s1").title);
      expect((await progressRows(page))[0]?.value.attemptId).not.toBe(failedAttempt);
    }
  }
});

test("V2 competing dispatchers expose distinct receipts until both use one shared authority", async ({
  page,
}) => {
  await openQueue(page);
  await startQueue(page);
  const split = structuredClone(alternative);
  const dispatchers = split.parts
    .filter((part) => part.type === "queue.dispatcher")
    .sort((a, b) => a.id.localeCompare(b.id));
  const stores = split.parts
    .filter((part) => part.type === "queue.records")
    .sort((a, b) => a.id.localeCompare(b.id));
  const second = dispatchers[1],
    other = stores[1],
    first = stores[0];
  if (!second || !other || !first) throw new Error("The two-authority fixture is missing.");
  const transaction = split.connections.find(
    (link) => link.from.node === second.id && link.from.port === "records",
  );
  if (!transaction) throw new Error("The second dispatcher route is missing.");
  transaction.to.node = other.id;
  await importQueueV2(page, split);
  await testQueue(page, false);
  await expect(page.locator(".queue-witnesses")).toContainText(
    messages["lab.workQueueV2.witness.overlap"],
  );
  await expandQueueState(page);
  for (const [index, store] of stores.entries()) {
    const receipt = page.locator(
      `.queue-node[data-actor-id="${store.id}"] > .queue-state-row[data-job-id="race"] .queue-receipt`,
    );
    await expect(receipt).toHaveCount(1);
    expect(await receiptFields(receipt)).toEqual(
      expectedReceipt(
        `${messages["challenge.workQueueV2.role.worker"]} ${index + 1}`,
        `${messages["challenge.workQueueV2.role.dispatcher"]} ${index + 1}`,
        `${messages["challenge.workQueueV2.role.store"]} ${index + 1}`,
        messages["challenge.workQueueV2.job.race"],
        1,
        1,
        61,
      ),
    );
  }
  await importQueueV2(page, alternative);
  await testQueue(page, true);
  await expandQueueState(page);
  await expect(
    page.locator(`.queue-node[data-actor-id="${other.id}"] > .queue-state-row`),
  ).toHaveCount(0);
  const receipt = page.locator(
    `.queue-node[data-actor-id="${first.id}"] > .queue-state-row[data-job-id="race"] .queue-receipt`,
  );
  expect(await receiptFields(receipt)).toEqual(
    expectedReceipt(
      `${messages["challenge.workQueueV2.role.worker"]} 1`,
      `${messages["challenge.workQueueV2.role.dispatcher"]} 1`,
      `${messages["challenge.workQueueV2.role.store"]} 1`,
      messages["challenge.workQueueV2.job.race"],
      1,
      1,
      61,
    ),
  );
  await traceSummary(
    page,
    1,
    messages["challenge.workQueueV2.command.prepare"],
    messages["challenge.workQueueV2.outcome.busy"],
  );
});

test("V2 shows the new receipt after expiry and retains the exact exhausted closure", async ({
  page,
}) => {
  test.setTimeout(180_000);
  await openQueue(page);
  await startQueue(page);
  for (let index = 1; index <= 4; index++) {
    await importQueueV2(page, alternative);
    await testQueue(page, true);
    await nextQueueStage(page);
  }
  await testQueue(page, true);
  await expandQueueState(page);
  const stores = alternative.parts
    .filter((part) => part.type === "queue.records")
    .sort((a, b) => a.id.localeCompare(b.id));
  const first = stores[0],
    second = stores[1];
  if (!first || !second) throw new Error("The shared design needs two stores.");
  const row = page.locator(
    `.queue-node[data-actor-id="${first.id}"] > .queue-state-row[data-job-id="stale"]`,
  );
  expect(await receiptFields(row.locator(".queue-receipt"))).toEqual(
    expectedReceipt(
      `${messages["challenge.workQueueV2.role.worker"]} 2`,
      `${messages["challenge.workQueueV2.role.dispatcher"]} 2`,
      `${messages["challenge.workQueueV2.role.store"]} 1`,
      messages["challenge.workQueueV2.job.stale"],
      2,
      2,
      140,
    ),
  );
  await traceSummary(
    page,
    86,
    messages["challenge.workQueueV2.command.callbackComplete"],
    messages["challenge.workQueueV2.outcome.invalidReceipt"],
  );
  await traceSummary(
    page,
    91,
    messages["challenge.workQueueV2.command.callbackComplete"],
    messages["challenge.workQueueV2.outcome.alreadyCompleted"],
  );
  await nextQueueStage(page);
  await testQueue(page, true);
  await expandQueueState(page);
  const retained = page
    .locator(`.queue-node[data-actor-id="${second.id}"] .queue-closure`)
    .filter({ has: page.locator('.queue-receipt[data-job-id="poison"]') });
  await expect(retained).toHaveCount(1);
  await expect(retained).toContainText(messages["challenge.workQueueV2.closeReason.failed"]);
  expect(await receiptFields(retained.locator(".queue-receipt"))).toEqual(
    expectedReceipt(
      `${messages["challenge.workQueueV2.role.worker"]} 3`,
      `${messages["challenge.workQueueV2.role.dispatcher"]} 1`,
      `${messages["challenge.workQueueV2.role.store"]} 1`,
      messages["challenge.workQueueV2.job.poison"],
      3,
      3,
      241,
    ),
  );
  const expired = page
    .locator(".queue-node .queue-closure")
    .filter({ has: page.locator('.queue-receipt[data-job-id="orphan"]') });
  await expect(expired).toHaveCount(1);
  await expect(expired).toContainText(messages["challenge.workQueueV2.closeReason.expired"]);
  expect(await receiptFields(expired.locator(".queue-receipt"))).toEqual(
    expectedReceipt(
      `${messages["challenge.workQueueV2.role.worker"]} 1`,
      `${messages["challenge.workQueueV2.role.dispatcher"]} 1`,
      `${messages["challenge.workQueueV2.role.store"]} 1`,
      messages["challenge.workQueueV2.job.orphan"],
      1,
      1,
      118,
    ),
  );
});

test.describe("V2 exclusion from ordinary boards", () => {
  test.use({ serviceWorkers: "block" });
  test("V2 roles stay absent from ordinary palettes and ordinary runs do not load lab WASM", async ({
    page,
    context,
  }) => {
    const labs: string[] = [];
    await context.route(/cogore_sim_labs_wasm[^/]*\.(?:js|wasm)(?:\?.*)?$/, (route) => {
      labs.push(route.request().url());
      return route.abort("failed");
    });
    await page.goto(queueUrl("/play/signal-01"));
    await expect(
      page.getByRole("application", { name: messages["board.system"], exact: true }),
    ).toBeVisible();
    // Build levels have no run button. Control+Enter makes the scored run.
    await expect(page.locator(".tray-part").first()).toBeEnabled({ timeout: 30_000 });
    await page.getByRole("button", { name: "Hint", exact: true }).focus();
    await page.keyboard.press("Control+Enter");
    await expect(page.locator(".play-report")).toBeVisible({ timeout: 30_000 });
    expect(labs).toEqual([]);
    await page.goto(queueUrl("/sandbox"));
    await expect(page.getByRole("application")).toBeVisible();
    // The sandbox catalog lists every ordinary part and no V2 queue role.
    const catalog = await partsCatalog(page);
    await expect(catalog.locator(".catalog-part").first()).toBeVisible();
    for (const [id, scope] of LAB_ONLY_PARTS) {
      if (scope !== "workQueueV2") continue;
      await expect(page.locator(`.catalog-part[data-part-type="${id}"]`)).toHaveCount(0);
    }
    expect(await page.locator(".catalog-part[data-part-type]").count()).toBeGreaterThan(20);
    await page.getByRole("button", { name: "Run test", exact: true }).click();
    await expect(
      page.getByRole("region", { name: "Simulation controls" }).getByRole("alert"),
    ).toHaveText(
      "Select a client part for requests. Add a client to the board if the list is empty.",
    );
    expect(labs).toEqual([]);
    await addBoardPart(page, "Users");
    await page.getByRole("button", { name: "Run test", exact: true }).click();
    await expect(page.getByRole("region", { name: "Sandbox results", exact: true })).toBeVisible({
      timeout: 30_000,
    });
    expect(labs).toEqual([]);
  });
});

test("V2 attempt, timeout and retry settings survive reload and control all carried runs", async ({
  page,
}) => {
  test.setTimeout(240_000);
  await openQueue(page);
  await startQueue(page);
  await importQueueV2(page, queueReference);
  const dispatcher = queueReference.parts.find((part) => part.type === "queue.dispatcher");
  const timer = queueReference.parts.find((part) => part.type === "queue.timer");
  const store = queueReference.parts.find((part) => part.type === "queue.records");
  if (!dispatcher || !timer || !store) throw new Error("The reference control parts are missing.");
  const selections = [
    { actor: inbox, key: "maxAttempts", before: 3, value: 2, min: 2, max: 3 },
    { actor: dispatcher.id, key: "visibilityTimeoutMs", before: 60, value: 61, min: 60, max: 61 },
    { actor: timer.id, key: "retryDelayMs", before: 10, value: 9, min: 9, max: 10 },
  ] as const;
  for (const selected of selections) {
    const panel = await inspectQueueV2Part(page, selected.actor);
    const field = panel.getByRole("spinbutton", {
      name: messages[`challenge.workQueueV2.control.${selected.key}`],
      exact: true,
    });
    await expect(field).toHaveAttribute("min", String(selected.min));
    await expect(field).toHaveAttribute("max", String(selected.max));
    await expect(field).toHaveValue(String(selected.before));
    await field.fill(String(selected.value));
    await field.press("Tab");
    await expect(field).toHaveValue(String(selected.value));
    await page.getByRole("button", { name: messages["board.undo"], exact: true }).click();
    await expect(field).toHaveValue(String(selected.before));
    await page.getByRole("button", { name: messages["board.redo"], exact: true }).click();
    await expect(field).toHaveValue(String(selected.value));
    for (const invalid of [selected.min - 1, selected.max + 1, selected.min + 0.5]) {
      await field.fill(String(invalid));
      await field.press("Tab");
      await expect(field).toHaveValue(String(selected.value));
    }
    await closeInspector(panel);
  }
  const changed = await exportQueueBoard(page);
  await reloadQueue(page);
  expect((await exportQueueBoard(page)).snapshot).toEqual(changed.snapshot);
  for (let index = 1; index <= 6; index++) {
    const board = await exportQueueBoard(page);
    for (const selected of selections)
      expect(board.snapshot.nodes[selected.actor]?.props[selected.key]).toBe(selected.value);
    await testQueue(page, true);
    if ([1, 3, 6].includes(index)) await expandQueueState(page);
    if (index === 1) {
      const receipt = await receiptFields(
        page.locator(
          `.queue-node[data-actor-id="${store.id}"] > .queue-state-row[data-job-id="race"] .queue-receipt`,
        ),
      );
      expect(receipt[messages["challenge.workQueueV2.field.deadline"]]).toBe("62 ms");
    }
    if (index === 3)
      await expect(page.locator(`.queue-node[data-actor-id="${timer.id}"]`)).toContainText(
        `${messages["challenge.workQueueV2.field.due"]}: 14 ms`,
      );
    if (index === 6) {
      const retained = page
        .locator(`.queue-node[data-actor-id="${store.id}"] .queue-closure`)
        .filter({
          has: page.locator('.queue-receipt[data-job-id="poison"]'),
        });
      await expect(retained).toHaveCount(1);
      const receipt = await receiptFields(retained.locator(".queue-receipt"));
      expect(receipt[messages["challenge.workQueueV2.field.attempts"]]).toBe("2");
      expect(receipt[messages["challenge.workQueueV2.field.generation"]]).toBe("2");
      await expect(retained).toContainText(messages["challenge.workQueueV2.closeReason.failed"]);
    }
    await nextQueueStage(page);
    const saved = (await progressRows(page))[0]?.value.stages[index - 1];
    if (!saved) throw new Error("The changed queue settings were not accepted.");
    for (const selected of selections)
      expect(
        saved.board.parts.find((part) => part.id === selected.actor)?.props[selected.key],
      ).toBe(selected.value);
  }
  await testQueue(page, true, "en", "pointer", true);
  const saved = (await progressRows(page))[0]?.value;
  const finalBoard = saved?.stages[5]?.board;
  if (!saved || !finalBoard) throw new Error("The carried final board is missing.");
  expect(saved.burnIn?.board).toEqual(finalBoard);
  expect(saved.burnIn?.result?.report.pass).toBe(true);
});
