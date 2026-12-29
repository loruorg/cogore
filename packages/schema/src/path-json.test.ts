import { describe, expect, it, vi } from "vitest";
import corpus from "../fixtures/path-json.json";
import {
  MAX_PATH_ARRAY_ITEMS,
  MAX_PATH_INPUT_BYTES,
  MAX_PATH_JSON_DEPTH,
  MAX_PATH_OBJECT_FIELDS,
  parsePathSelectionJson,
  parsePathSpecJson,
} from "./path-json.js";

describe("bounded raw Path input", () => {
  it("uses the native raw corpus and preserves accepted data", () => {
    for (const row of corpus.cases) {
      const parse = row.target === "spec" ? parsePathSpecJson : parsePathSelectionJson;
      if (row.valid) expect(parse(row.raw), row.name).toEqual(row.expected);
      else expect(() => parse(row.raw), row.name).toThrow();
    }
  });

  it("checks UTF-8 bytes before parsing, including the exact boundary", () => {
    const raw = '{"controls":[]}'.padEnd(MAX_PATH_INPUT_BYTES, " ");
    expect(parsePathSelectionJson(raw)).toEqual({ controls: [] });
    expect(() => parsePathSelectionJson(`${raw} `)).toThrow(/2 MiB/);
    expect(() => parsePathSelectionJson(`!${raw}`)).toThrow(/2 MiB/);
    expect(() => parsePathSpecJson(`{"extra":"${"é".repeat(MAX_PATH_INPUT_BYTES / 2)}"}`)).toThrow(
      /2 MiB/,
    );
    expect(() => parsePathSpecJson(`{"extra":"${"😀".repeat(MAX_PATH_INPUT_BYTES / 4)}"}`)).toThrow(
      /2 MiB/,
    );
  });

  it("bounds containers and object fields before constructing a typed tree", () => {
    for (const depth of [MAX_PATH_JSON_DEPTH, MAX_PATH_JSON_DEPTH + 1]) {
      const run = () => parsePathSelectionJson(`${"[".repeat(depth)}0${"]".repeat(depth)}`);
      expect(run).toThrow();
      if (depth > MAX_PATH_JSON_DEPTH) expect(run).toThrow(/nesting/);
      else expect(run).not.toThrow(/nesting/);
    }
    for (const count of [MAX_PATH_OBJECT_FIELDS, MAX_PATH_OBJECT_FIELDS + 1]) {
      const fields = Array.from({ length: count }, (_, i) => `"k${i}":0`).join(",");
      const run = () => parsePathSelectionJson(`{${fields}}`);
      expect(run).toThrow();
      if (count > MAX_PATH_OBJECT_FIELDS) expect(run).toThrow(/fields exceed/);
      else expect(run).not.toThrow(/fields exceed/);
    }
    for (const count of [MAX_PATH_ARRAY_ITEMS, MAX_PATH_ARRAY_ITEMS + 1]) {
      const run = () => parsePathSelectionJson(`[${Array(count).fill("0").join(",")}]`);
      expect(run).toThrow();
      if (count > MAX_PATH_ARRAY_ITEMS) expect(run).toThrow(/array items/);
      else expect(run).not.toThrow(/array items/);
    }
  });

  it("rejects literal or escaped unpaired surrogates", () => {
    for (const value of ["\ud800", "\udc00", "\\ud800", "\\udc00"])
      expect(() => parsePathSelectionJson(`{"controls":[],"bad":"${value}"}`)).toThrow(
        /Invalid Unicode/,
      );
    const raw = '{"controls":[],"bad":"\\ud800"}';
    const parse = vi.spyOn(JSON, "parse");
    try {
      expect(() => parsePathSelectionJson(raw)).toThrow(/Invalid Unicode/);
      expect(parse).not.toHaveBeenCalledWith(raw);
    } finally {
      parse.mockRestore();
    }
  });

  it("compares decoded keys only inside each object", () => {
    expect(() => parsePathSelectionJson('{"controls":[],"\\u0063ontrols":[]}')).toThrow(/repeated/);
    const raw =
      '{"controls":[{"kind":"distance","controlId":"a","valueUm":0},{"kind":"distance","controlId":"b","valueUm":1}]}';
    expect(parsePathSelectionJson(raw)).toEqual(JSON.parse(raw));
  });
});
