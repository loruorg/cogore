import { type Locale, type Messages, message } from "@cogore/i18n";
import { validateWorkQueueSpec, type WorkQueueResult } from "@cogore/schema";
import { createElement } from "react";
import { renderToStaticMarkup } from "react-dom/server";
import { expect, it } from "vitest";
import source from "../../../../../crates/cli/tests/fixtures/work-queue-v1/challenges/work-queue.json";
import de from "../../../../../packages/i18n/messages/de.json";
import en from "../../../../../packages/i18n/messages/en.json";
import es from "../../../../../packages/i18n/messages/es.json";
import fr from "../../../../../packages/i18n/messages/fr.json";
import italian from "../../../../../packages/i18n/messages/it.json";
import ja from "../../../../../packages/i18n/messages/ja.json";
import ko from "../../../../../packages/i18n/messages/ko.json";
import pt from "../../../../../packages/i18n/messages/pt.json";
import ru from "../../../../../packages/i18n/messages/ru.json";
import tr from "../../../../../packages/i18n/messages/tr.json";
import zh from "../../../../../packages/i18n/messages/zh.json";
import { QueueState, queueLabels } from "./QueueState";

it("provides every typed queue display label in all 11 locales", () => {
  const texts: Record<Locale, Messages> = { en, fr, de, es, pt, it: italian, ru, tr, zh, ja, ko };
  const keys = new Set(Object.values(queueLabels).flatMap((group) => Object.values(group)));
  for (const [locale, words] of Object.entries(texts)) {
    expect(
      Object.keys(words)
        .filter((key) => key.startsWith("challenge.queue."))
        .sort(),
      locale,
    ).toEqual([...keys].sort());
    for (const key of keys) {
      expect(words[key].trim(), `${locale}: ${key}`).not.toBe("");
      expect(words[key], `${locale}: ${key}`).not.toContain("\u2014");
      expect(message(key, words), `${locale}: ${key}`).toBe(words[key]);
    }
  }
});

it("renders translated queue states and failure causes while keeping diagnostic IDs", () => {
  const result: WorkQueueResult = {
    modelVersion: "work-queue/1",
    status: "exhausted",
    pass: false,
    timeMs: 100,
    cursor: 1,
    settings: validateWorkQueueSpec(source.stages[0]?.level.lab.source).defaults,
    metrics: {
      enqueued: 1,
      reservations: 1,
      completed: 0,
      failures: 1,
      expirations: 0,
      retriesReady: 0,
      deadLetters: 0,
      lost: 0,
    },
    jobs: [
      { id: "job-1", attempts: 0, acceptedOrder: null, state: { kind: "notEnqueued" } },
      {
        id: "job-2",
        attempts: 1,
        acceptedOrder: 0,
        state: { kind: "retryWait", readyAtMs: 110 },
      },
    ],
    calls: [],
    workers: [],
    pendingEvents: [],
    trace: [
      {
        cursor: 1,
        event: {
          atMs: 100,
          phase: 2,
          serial: 0,
          action: { kind: "authored", operationId: "op001" },
        },
        outcome: { kind: "rejected", reason: "invalidReceipt" },
        violations: ["staleWrite", "wrongWorker"],
      },
    ],
  };
  const html = renderToStaticMarkup(
    createElement(QueueState, {
      result,
      t: (key) => message(key, ja),
      onScrub: () => {},
      busy: false,
    }),
  );
  for (const key of [
    "challenge.queue.eventsDone",
    "challenge.queue.notSubmitted",
    "challenge.queue.waitingRetry",
    "challenge.queue.operation",
    "challenge.queue.rejected",
    "challenge.queue.invalidReceipt",
    "challenge.queue.oldReceiptWrite",
    "challenge.queue.wrongWorker",
  ] as const)
    expect(html).toContain(ja[key]);
  expect(html).toContain("<code>job-1</code>");
  expect(html).toContain("<code>op001</code>");
  for (const value of ["notEnqueued", "retryWait", "invalidReceipt", "staleWrite", "wrongWorker"])
    expect(html).not.toContain(value);
});
