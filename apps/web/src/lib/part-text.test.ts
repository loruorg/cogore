import { readdirSync, readFileSync } from "node:fs";
import { BoardModel, canonicalizeBoard, createDocument, partName } from "@cogore/board";
import type { Locale, Messages } from "@cogore/i18n";
import type { PartSpec, PropertySpec } from "@cogore/schema";
import { createElement } from "react";
import { renderToStaticMarkup } from "react-dom/server";
import { describe, expect, it, vi } from "vitest";
import partHelp from "../../../../packages/content/text/en/parts.json";
import de from "../../../../packages/i18n/messages/de.json";
import en from "../../../../packages/i18n/messages/en.json";
import es from "../../../../packages/i18n/messages/es.json";
import fr from "../../../../packages/i18n/messages/fr.json";
import italian from "../../../../packages/i18n/messages/it.json";
import ja from "../../../../packages/i18n/messages/ja.json";
import ko from "../../../../packages/i18n/messages/ko.json";
import pt from "../../../../packages/i18n/messages/pt.json";
import ru from "../../../../packages/i18n/messages/ru.json";
import tr from "../../../../packages/i18n/messages/tr.json";
import zh from "../../../../packages/i18n/messages/zh.json";
import { PropertyField } from "../features/board/PropertyField";
import { Inspector } from "../features/play/Inspector";
import { Knob } from "../features/play/Knob";
import { Tray } from "../features/play/Tray";
import { translator } from "./i18n-core";
import {
  partInfo,
  partLine,
  partTitle,
  propName,
  propUnit,
  propValue,
  shortHelp,
} from "./part-text";
import { namedProperties, namedValues, propertyName, propertyValue } from "./property-labels";

// React islands read the page language through `useMessages`. These tests set it to French.
const page = vi.hoisted(() => ({ texts: {} as Record<string, string> }));
vi.mock("./i18n", async (load) => {
  const actual = await load<typeof import("./i18n")>();
  return {
    ...actual,
    useMessages: () => ({ locale: "fr", t: actual.translator(page.texts as Partial<Messages>) }),
  };
});
page.texts = fr;

const texts: Record<Locale, Messages> = { en, fr, de, es, pt, it: italian, ru, tr, zh, ja, ko };
const english: Record<string, string> = en;
const help: Record<string, string> = partHelp;
const folder = new URL("../../../../packages/content/catalog/parts/", import.meta.url);
const catalog: PartSpec[] = readdirSync(folder)
  .filter((file) => file.endsWith(".json"))
  .map((file) => JSON.parse(readFileSync(new URL(file, folder), "utf8")) as PartSpec);
const settings = [...new Set(catalog.flatMap((part) => Object.keys(part.props)))];
const options = [
  ...new Set(
    catalog.flatMap((part) =>
      Object.values(part.props).flatMap((spec) => (spec.type === "string" ? spec.values : [])),
    ),
  ),
];
const partKeys = Object.keys(en).filter((key) => /^part\.(name|info|short)\./.test(key));
const propKeys = Object.keys(en).filter((key) => key.startsWith("prop."));

describe("part text messages", () => {
  it("names and describes every catalog part in English, as the English sources do", () => {
    expect(catalog.length).toBeGreaterThan(100);
    for (const { id } of catalog) {
      expect(english[`part.name.${id}`], id).toBe(partName(id));
      expect(english[`part.info.${id}`], id).toBe(help[id]);
    }
    for (const key of partKeys.filter((key) => key.startsWith("part.name.")))
      expect(english[key], key).toBe(partName(key.slice("part.name.".length)));
  });

  it("names every catalog setting, every named setting and every option in English", () => {
    for (const key of new Set([...settings, ...namedProperties]))
      expect(english[`prop.${key}`], key).toBe(propertyName(key));
    for (const value of new Set([...options, ...namedValues]))
      expect(english[`prop.value.${value}`], value).toBe(propertyValue(value));
  });

  it("has every part and setting key in all 11 locales", () => {
    expect(partKeys.length).toBeGreaterThan(260);
    expect(propKeys.length).toBeGreaterThan(390);
    for (const [locale, words] of Object.entries(texts)) {
      const local: Record<string, string> = words;
      for (const key of [...partKeys, ...propKeys]) {
        expect(local[key]?.trim(), `${locale}: ${key}`).toBeTruthy();
        expect(local[key], `${locale}: ${key}`).not.toContain("\u2014");
      }
    }
  });
});

describe("part text lookups", () => {
  const t = translator(fr);
  const englishT = translator();

  it("keeps the English dock line of every part", () => {
    for (const { id } of catalog)
      expect(partLine(englishT, id), id).toBe(shortHelp(help[id] ?? ""));
    expect(partLine(englishT, "cache.redis")).toBe(
      "Answers repeated reads in under a millisecond.",
    );
    expect(partLine(englishT, "host.gpu.h100")).toBe(
      "A large GPU server for model training and fast inference.",
    );
  });

  it("follows the page language", () => {
    expect(partTitle(t, "cache.redis")).toBe("Cache Redis");
    expect(partInfo(t, "cache.redis")).toBe(fr["part.info.cache.redis"]);
    expect(partLine(t, "cache.redis")).toBe(fr["part.short.cache.redis"]);
    expect(propName(t, "readQuorum")).toBe("Quorum de lecture");
    expect(propValue(t, "round_robin")).toBe(fr["prop.value.round_robin"]);
    expect(propUnit(t, "chunkBytes", null)).toBe("octets");
    expect(propUnit(t, "timeoutMs", null)).toBe("ms");
  });

  it("uses the first sentence as the dock line, also in Japanese", () => {
    const line = partLine(translator(ja), "cache.local");
    expect(ja["part.info.cache.local"].startsWith(line ?? "-")).toBe(true);
    expect(line?.endsWith("。")).toBe(true);
    expect(line).not.toBe(ja["part.info.cache.local"]);
  });

  it("falls back to the English source for a part or setting with no message", () => {
    expect(partTitle(t, "lab.new-part")).toBe(partName("lab.new-part"));
    expect(partInfo(t, "lab.new-part")).toBeUndefined();
    expect(partLine(t, "lab.new-part")).toBeUndefined();
    expect(propName(t, "queueDepthLimit")).toBe("Queue depth limit");
    expect(propValue(t, "least_loaded")).toBe("Least loaded");
  });
});

describe("part text in the play screens", () => {
  it("shows French part names and lines in the dock", () => {
    const html = renderToStaticMarkup(
      createElement(Tray, {
        parts: ["cache.redis", "db.postgres"],
        api: { current: null },
        disabled: false,
        attention: false,
      }),
    );
    expect(html).toContain(">Cache Redis<");
    expect(html).toContain(fr["part.short.cache.redis"]);
    expect(html).toContain(">Postgres<");
    expect(html).not.toContain("Redis cache");
  });

  it("shows French setting names in knobs and fields", () => {
    const quorum: PropertySpec = {
      type: "number",
      default: 1,
      min: 1,
      max: 9,
      integer: true,
      editable: true,
      unit: null,
    };
    const knob = renderToStaticMarkup(
      createElement(Knob, {
        name: "readQuorum",
        spec: quorum,
        value: 2,
        start: 1,
        disabled: false,
        commit: () => {},
      }),
    );
    expect(knob).toContain("Quorum de lecture");
    const field = renderToStaticMarkup(
      createElement(PropertyField, {
        name: "chunkBytes",
        spec: { ...quorum, max: 1e9 },
        value: 4096,
        disabled: false,
        commit: () => {},
      }),
    );
    expect(field).toContain(`${fr["prop.chunkBytes"]} (octets)`);
  });

  it("shows the French part name and description in the inspector", () => {
    const redis = catalog.find((part) => part.id === "cache.redis");
    if (!redis) throw new Error("The catalog has no Redis cache.");
    const model = new BoardModel(
      createDocument(
        canonicalizeBoard({
          parts: [{ id: "cache", type: "cache.redis", props: {} }],
          links: [],
        } as unknown as Parameters<typeof canonicalizeBoard>[0]),
      ),
      new Map([[redis.id, redis]]),
    );
    const html = renderToStaticMarkup(
      createElement(Inspector, {
        model,
        id: "cache",
        fixedTopology: true,
        disabled: false,
        done: () => {},
        failed: () => {},
        knobs: ["ttlS", "sizeGb"],
      }),
    );
    expect(html).toContain("Cache Redis");
    expect(html).toContain(fr["prop.sizeGb"]);
  });
});
