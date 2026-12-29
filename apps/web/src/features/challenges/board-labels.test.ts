import { BoardModel, canonicalizeBoard, createDocument, simulationSnapshot } from "@cogore/board";
import type { Locale, Messages } from "@cogore/i18n";
import type { BoardSnapshot, LevelSpec, PartSpec, PropertySpec } from "@cogore/schema";
import { createElement } from "react";
import { renderToStaticMarkup } from "react-dom/server";
import { expect, it } from "vitest";
import source from "../../../../../crates/cli/tests/fixtures/work-queue-v1/challenges/work-queue.json";
import producer from "../../../../../packages/content/catalog/parts/client.web.json";
import queue from "../../../../../packages/content/catalog/parts/queue.work.json";
import worker from "../../../../../packages/content/catalog/parts/svc.worker.json";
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
import { BoardControls, boardLabelDefaults } from "../board/Board";
import { ConnectionFields, connectionLabelDefaults } from "../board/ConnectionFields";
import { PropertyField } from "../board/PropertyField";
import {
  accountMessageKeys,
  createChallengeBoardLabels,
  workQueuePropertyKeys,
} from "./board-labels";

const texts: Record<Locale, Messages> = { en, fr, de, es, pt, it: italian, ru, tr, zh, ja, ko };
function model() {
  const level = source.stages.at(-1)?.level as unknown as LevelSpec;
  return new BoardModel(
    createDocument(canonicalizeBoard(level.given as BoardSnapshot)),
    new Map([producer, queue, worker].map((part) => [part.id, part as PartSpec])),
    level,
  );
}
function field(name: keyof typeof queue.props, words: Messages = ja, localized = true) {
  const presentation = createChallengeBoardLabels(words, words === en ? "en" : "ja");
  return renderToStaticMarkup(
    createElement(PropertyField, {
      name,
      spec: queue.props[name] as PropertySpec,
      value: queue.props[name].default,
      disabled: false,
      commit: () => {},
      ...(localized ? { labels: presentation.propertyLabels["queue.work"]?.[name] } : {}),
    }),
  );
}

it("supplies every board, queue property and account key with the same parameters in all 11 locales", () => {
  const expected = [
    ...Object.keys(boardLabelDefaults).map((key) => `board.${key}`),
    ...Object.keys(connectionLabelDefaults).map((key) => `board.connection.${key}`),
    "board.selectAll",
    // Counted nouns: one key for each plural form.
    ...["replicas", "connections", "parts"].flatMap((noun) =>
      ["zero", "one", "two", "few", "many", "other"].map((form) => `board.${noun}.${form}`),
    ),
    // Rate units on board links. The board reads them itself, not through the labels.
    ...["hits", "reads", "writes"].map((key) => `board.unit.${key}`),
    ...workQueuePropertyKeys.map((key) => `challenge.workQueue.${key}`),
    ...["compareAndSet", "readThenWrite", "receipt", "jobId", "producer", "queue", "worker"].map(
      (key) => `challenge.workQueue.${key}`,
    ),
    ...accountMessageKeys,
  ];
  for (const [locale, words] of Object.entries(texts)) {
    for (const key of expected) {
      const value = words[key as keyof Messages];
      expect(value?.trim(), `${locale}: ${key}`).toBeTruthy();
      expect(value, `${locale}: ${key}`).not.toContain("\u2014");
      expect(value.match(/\{\w+\}/g)?.sort() ?? [], `${locale}: ${key}`).toEqual(
        en[key as keyof Messages].match(/\{\w+\}/g)?.sort() ?? [],
      );
    }
    expect(
      Object.keys(words)
        .filter((key) => key.startsWith("board.") || key.startsWith("challenge.workQueue."))
        .sort(),
    ).toEqual(
      expected
        .filter((key) => !accountMessageKeys.includes(key as (typeof accountMessageKeys)[number]))
        .sort(),
    );
  }
});

it("renders all eight Japanese queue field names as visible and accessible labels", () => {
  for (const key of workQueuePropertyKeys) {
    const html = field(key);
    expect(html).toContain(`aria-label="${ja[`challenge.workQueue.${key}`]}"`);
    expect(html).not.toContain(`aria-label="${key}"`);
    expect(html).toContain(ja[`challenge.workQueue.${key}`]);
  }
});

it("keeps each translated enum option at its exact accepted model value", () => {
  const board = model();
  try {
    for (const name of ["reservationMode", "completionMode"] as const) {
      const html = field(name);
      const options = [...html.matchAll(/<option value="([^"]+)"[^>]*>([^<]+)<\/option>/g)];
      expect(options).toHaveLength(2);
      for (const [, value, label] of options) {
        expect(label).not.toBe(value);
        expect(label).toBe(ja[`challenge.workQueue.${value}` as keyof Messages]);
        board.setProperty(["wqQueue00001"], name, value);
        expect(
          simulationSnapshot(board.doc).parts.find((part) => part.id === "wqQueue00001")?.props[
            name
          ],
        ).toBe(value);
        expect(() => board.setProperty(["wqQueue00001"], name, label)).toThrow();
      }
    }
  } finally {
    board.destroy();
    board.doc.destroy();
  }
});

it("shows readable English field names and option values when no override is supplied", () => {
  const html = field("reservationMode", en, false);
  expect(html).toContain('aria-label="Reservation mode"');
  expect(html).toContain('value="compareAndSet" selected="">Compare and set</option>');
  expect(html).toContain('value="readThenWrite">Read then write</option>');
  expect(field("deadLetters", en, false)).toContain('aria-label="Dead letters"');
});

it("renders Japanese board and trace controls while default callers keep English text", () => {
  const board = model();
  try {
    const common = { model: board, save: async () => {}, title: "Queue", fixedTopology: true };
    const translated = createChallengeBoardLabels(ja, "ja");
    const html = renderToStaticMarkup(createElement(BoardControls, { ...common, ...translated }));
    for (const key of [
      "controls",
      "system",
      "structure",
      "undo",
      "redo",
      "parts",
      "help",
      "zoomOut",
      "zoomIn",
      "fit",
      "importFile",
      "partActions",
      "inspect",
      "export",
      "saveLocal",
    ] as const)
      expect(html).toContain(ja[`board.${key}`]);
    expect(html).not.toContain("Board controls");
    const original = renderToStaticMarkup(createElement(BoardControls, common));
    expect(original).toContain('aria-label="Board controls"');
    expect(original).toContain("Undo");
    const trace = renderToStaticMarkup(
      createElement(ConnectionFields, {
        model: board,
        id: "wqInput00001",
        perform: (action) => action(),
        fixedTopology: true,
        labels: translated.labels.connection,
      }),
    );
    for (const key of [
      "protocol",
      "automaticBandwidth",
      "automaticLatency",
      "backoff",
      "keepAlive",
      "cut",
      "delete",
    ] as const)
      expect(trace).toContain(ja[`board.connection.${key}`]);
    expect(trace).toContain('value="exponential"');
    expect(trace).toContain(ja["board.connection.exponential"]);
  } finally {
    board.destroy();
    board.doc.destroy();
  }
});

it("counts parts and connections in the plural forms of each locale", () => {
  const count = (locale: Locale) => createChallengeBoardLabels(texts[locale], locale).labels.count;
  expect([0, 1, 2].map((n) => count("en")("connections", n))).toEqual([
    "0 connections",
    "1 connection",
    "2 connections",
  ]);
  expect([1, 3, 5, 21].map((n) => count("ru")("parts", n))).toEqual([
    "1 компонент",
    "3 компонента",
    "5 компонентов",
    "21 компонент",
  ]);
  expect([0, 1].map((n) => count("pt")("replicas", n))).toEqual(["0 réplicas", "1 réplica"]);
  expect(count("de")("connections", 1000)).toBe("1.000 Verbindungen");
});
